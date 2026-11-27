//! The only HTTP code: one shared client that sends the requests the web providers build.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use reqwest::header::{HeaderName, HeaderValue};
use tokio::sync::Semaphore;

use crate::core::providers::{Failure, Method, Request, Response};
use crate::core::utilities;

/// The user agent of every request that does not set its own.
pub const USER_AGENT: &str = "betterusebot (+https://github.com/z7vian/betterusebot)";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
/// Most bytes of one decompressed response body.
const MAX_BODY: usize = 4 << 20;
/// Most requests in flight to one host.
const PER_HOST: usize = 4;
/// The pause after a 429 that gave no usable `Retry-After`.
const DEFAULT_PAUSE: Duration = Duration::from_secs(30);
/// The longest pause a `Retry-After` may ask for.
const MAX_PAUSE: Duration = Duration::from_secs(3600);
/// Most body bytes kept for reuse across all responses.
const MAX_KEPT: usize = 32 << 20;
/// Most redirects [`Fetch::final_url`] follows.
const MAX_REDIRECTS: usize = 10;

pub struct Fetch {
    client: reqwest::Client,
    /// Follows redirects only to public addresses, for links users send.
    expander: reqwest::Client,
    hosts: Mutex<HashMap<String, Arc<Host>>>,
    kept: Mutex<HashMap<Kept, (Instant, Response)>>,
}

struct Host {
    slots: Semaphore,
    paused_until: Mutex<Option<Instant>>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Kept {
    method: Method,
    url: String,
    body: Option<Vec<u8>>,
}

impl Fetch {
    /// Builds the clients: rustls on ring with the webpki roots, a 3 s connect timeout, gzip and redirects.
    pub fn new() -> Result<Fetch, String> {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        // Another part of the process may have installed one first; the client below names ring itself.
        let _ = rustls::crypto::CryptoProvider::install_default(rustls::crypto::ring::default_provider());
        let roots: rustls::RootCertStore = webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect();
        let tls = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| format!("tls: {e}"))?
            .with_root_certificates(roots)
            .with_no_client_auth();
        let builder = |tls: rustls::ClientConfig| {
            reqwest::Client::builder()
                .tls_backend_preconfigured(tls)
                .user_agent(USER_AGENT)
                .connect_timeout(CONNECT_TIMEOUT)
        };
        let client = builder(tls.clone()).build().map_err(|e| format!("http client: {}", e.without_url()))?;
        let expander = builder(tls)
            .redirect(reqwest::redirect::Policy::custom(redirect))
            .build()
            .map_err(|e| format!("http client: {}", e.without_url()))?;
        Ok(Fetch { client, expander, hosts: Mutex::default(), kept: Mutex::default() })
    }

    /// Where `url` leads: HEAD first, then GET when HEAD fails or is refused, following at most 10 redirects and
    /// none to a private address. The final status and URL; the body is never read.
    pub async fn final_url(&self, url: &str, timeout: Duration) -> Result<(u16, String), Failure> {
        let url = reqwest::Url::parse(url).map_err(|_| Failure::Changed)?;
        if !public(&url) {
            return Err(Failure::Blocked);
        }
        let host = self.host(url.host_str().unwrap_or_default());
        host.check()?;
        let _slot = host.slots.acquire().await.map_err(|_| Failure::Network)?;
        let reply = match self.expander.head(url.clone()).timeout(timeout).send().await {
            Ok(reply) if reply.status().as_u16() < 400 => reply,
            _ => self.expander.get(url).timeout(timeout).send().await.map_err(|e| failure(&e))?,
        };
        let status = reply.status().as_u16();
        if status == 429 {
            let pause = reply.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(retry_after);
            host.pause(pause.unwrap_or(DEFAULT_PAUSE));
            return Err(Failure::RateLimited);
        }
        Ok((status, reply.url().to_string()))
    }

    /// Sends `request`, giving up after `timeout`. Reuses a kept response of an identical request.
    pub async fn send(&self, request: &Request, timeout: Duration) -> Result<Response, Failure> {
        let kept = (request.keep_secs > 0).then(|| Kept::of(request));
        if let Some(response) = kept.as_ref().and_then(|k| self.reuse(k)) {
            return Ok(response);
        }
        let url = reqwest::Url::parse(&request.url).map_err(|_| Failure::Changed)?;
        let host = self.host(url.host_str().unwrap_or_default());
        host.check()?;
        let _slot = host.slots.acquire().await.map_err(|_| Failure::Network)?;
        host.check()?;

        let method = match request.method {
            Method::Get => reqwest::Method::GET,
            Method::Post => reqwest::Method::POST,
        };
        let mut builder = self.client.request(method, url).timeout(timeout);
        for (name, value) in &request.headers {
            let name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| Failure::Changed)?;
            let value = HeaderValue::from_str(value).map_err(|_| Failure::Changed)?;
            builder = builder.header(name, value);
        }
        if let Some(body) = &request.body {
            builder = builder.body(body.clone());
        }
        let mut reply = builder.send().await.map_err(|e| failure(&e))?;
        let status = reply.status().as_u16();
        if status == 429 {
            let pause = reply.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(retry_after);
            host.pause(pause.unwrap_or(DEFAULT_PAUSE));
            return Err(Failure::RateLimited);
        }
        let headers = reply
            .headers()
            .iter()
            .filter_map(|(name, value)| Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned())))
            .collect();
        let mut body = Vec::new();
        while let Some(chunk) = reply.chunk().await.map_err(|e| failure(&e))? {
            if body.len() + chunk.len() > MAX_BODY {
                return Err(Failure::Changed);
            }
            body.extend_from_slice(&chunk);
        }
        let response = Response { status, headers, body };
        if let Some(kept) = kept.filter(|_| (200..300).contains(&status)) {
            self.keep(kept, Duration::from_secs(u64::from(request.keep_secs)), &response);
        }
        Ok(response)
    }

    fn host(&self, name: &str) -> Arc<Host> {
        let mut hosts = self.hosts.lock().unwrap_or_else(PoisonError::into_inner);
        let host = hosts.entry(name.to_ascii_lowercase()).or_insert_with(Host::shared);
        Arc::clone(host)
    }

    fn reuse(&self, kept: &Kept) -> Option<Response> {
        let map = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        map.get(kept).filter(|(until, _)| *until > Instant::now()).map(|(_, response)| response.clone())
    }

    fn keep(&self, kept: Kept, secs: Duration, response: &Response) {
        let size = response.body.len();
        if size > MAX_KEPT {
            return;
        }
        let now = Instant::now();
        let mut map = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        map.retain(|_, (until, _)| *until > now);
        let mut total: usize = map.values().map(|(_, r)| r.body.len()).sum();
        while total + size > MAX_KEPT {
            let Some(first) = map.iter().min_by_key(|(_, (until, _))| *until).map(|(k, _)| k.clone()) else {
                break;
            };
            if let Some((_, gone)) = map.remove(&first) {
                total -= gone.body.len();
            }
        }
        map.insert(kept, (now + secs, response.clone()));
    }
}

impl Kept {
    fn of(request: &Request) -> Kept {
        Kept { method: request.method, url: request.url.clone(), body: request.body.clone() }
    }
}

impl Host {
    fn shared() -> Arc<Host> {
        Arc::new(Host { slots: Semaphore::new(PER_HOST), paused_until: Mutex::new(None) })
    }

    /// Fails fast while the host asked us to wait.
    fn check(&self) -> Result<(), Failure> {
        let paused = self.paused_until.lock().unwrap_or_else(PoisonError::into_inner);
        match *paused {
            Some(until) if until > Instant::now() => Err(Failure::RateLimited),
            _ => Ok(()),
        }
    }

    fn pause(&self, pause: Duration) {
        let until = Instant::now() + pause.min(MAX_PAUSE);
        let mut paused = self.paused_until.lock().unwrap_or_else(PoisonError::into_inner);
        *paused = Some(paused.map_or(until, |old| old.max(until)));
    }
}

/// The delay of a `Retry-After` given in seconds; its HTTP-date form gets the default pause.
pub fn retry_after(value: &str) -> Option<Duration> {
    value.trim().parse().ok().map(Duration::from_secs)
}

fn failure(e: &reqwest::Error) -> Failure {
    if e.is_timeout() { Failure::Timeout } else { Failure::Network }
}

/// The redirect rule of [`Fetch::final_url`].
fn redirect(attempt: reqwest::redirect::Attempt) -> reqwest::redirect::Action {
    if attempt.previous().len() > MAX_REDIRECTS {
        attempt.error("too many redirects")
    } else if public(attempt.url()) {
        attempt.follow()
    } else {
        attempt.error("a redirect to a private address")
    }
}

fn public(url: &reqwest::Url) -> bool {
    matches!(url.scheme(), "http" | "https") && url.host_str().is_some_and(utilities::public_host)
}
