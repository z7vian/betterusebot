//! Web providers as pure data: which request to send for a query, and what each response means. Sending the requests
//! lives outside core (`crate::fetch`), so every site is tested on saved responses.

pub mod appstore;
pub mod audible;
pub mod bookmyshow;
pub mod botapi;
pub mod coub;
pub mod cve;
pub mod dailymotion;
pub mod debug;
pub mod devto;
pub mod emojipedia;
pub mod generation;
pub mod giphy;
pub mod googleimages;
pub mod klipy;
pub mod knowyourmeme;
pub mod kobo;
pub mod mtproto;
pub mod netflix;
pub mod play;
pub mod sitesearch;
pub mod sonyliv;
pub mod tenor;
pub mod translit;
pub mod urban;
pub mod vimeo;
pub mod xkcd;

use std::borrow::Cow;

use super::answer::Answer;
use super::catalog::{CategoryId, ProviderId};

/// Most results one inline answer may hold.
pub const MAX_RESULTS: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Method {
    Get,
    Post,
}

/// One HTTP request.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Request {
    pub method: Method,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    /// Seconds the response may be reused for an identical request; 0 never reuses it.
    pub keep_secs: u32,
}

impl Request {
    pub fn get(url: impl Into<String>) -> Request {
        Request { method: Method::Get, url: url.into(), headers: Vec::new(), body: None, keep_secs: 0 }
    }

    pub fn post(url: impl Into<String>, body: impl Into<Vec<u8>>) -> Request {
        Request { method: Method::Post, url: url.into(), headers: Vec::new(), body: Some(body.into()), keep_secs: 0 }
    }

    #[must_use]
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Request {
        self.headers.push((name.into(), value.into()));
        self
    }

    #[must_use]
    pub fn keep(mut self, secs: u32) -> Request {
        self.keep_secs = secs;
        self
    }
}

/// One HTTP response, body already decompressed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    /// Header names in lowercase.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    pub fn text(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(&self.body)
    }
}

/// Why a search gave no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Failure {
    /// The site did not answer in time.
    Timeout,
    /// The site asked us to slow down.
    RateLimited,
    /// The site refused us (403, captcha, bad key).
    Blocked,
    /// The response no longer has the shape the parser expects.
    Changed,
    /// The `.env` key this site needs is not set.
    NoKey,
    /// The site could not be reached.
    Network,
}

impl Failure {
    pub fn text(self) -> &'static str {
        match self {
            Failure::Timeout => "the site is slow, try again",
            Failure::RateLimited => "too many searches, try again later",
            Failure::Blocked => "the site refused the search",
            Failure::Changed => "the site changed, search is broken",
            Failure::NoKey => "not available yet",
            Failure::Network => "the site cannot be reached",
        }
    }
}

/// Where a search stands after a step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Done(Answer),
    /// Send `request`, then call [`Site::step`] with its response and this `carry`.
    Next {
        request: Request,
        carry: String,
    },
    Fail(Failure),
}

/// What a search knows about itself.
#[derive(Clone, Copy, Debug)]
pub struct Ctx<'a> {
    /// The search text, trimmed, never empty.
    pub query: &'a str,
    /// The `next_offset` of the previous page; empty for the first page.
    pub offset: &'a str,
    /// The site's `.env` key, when it needs one and it is set.
    pub key: Option<&'a str>,
    /// Two-letter store region, lowercase (`in`, `us`).
    pub region: &'a str,
}

/// One web provider.
pub trait Site: Sync {
    /// The `.env` key the site needs; `None` when it needs none.
    fn key(&self) -> Option<&'static str> {
        None
    }

    /// The keyless site that answers instead when [`Site::key`] is not set, such as a scraper of the site's own pages.
    fn fallback(&self) -> Option<&'static dyn Site> {
        None
    }

    /// The first step: usually `Next` with the first request; `Done` when no request is needed.
    fn start(&self, ctx: &Ctx<'_>) -> Step;

    /// The next step, given the response to the request of the previous one.
    fn step(&self, ctx: &Ctx<'_>, carry: &str, response: &Response) -> Step;

    /// The text of the button above an empty answer, after `failure`.
    fn status(&self, failure: Failure) -> String {
        failure.text().to_owned()
    }
}

/// The web provider behind a catalog entry. Generation (7, 1) is not here: it answers after the result is chosen.
pub fn site(category: CategoryId, provider: ProviderId) -> Option<&'static dyn Site> {
    let site: &'static dyn Site = match (category, provider) {
        (1, 23) => &xkcd::XKCD,
        (2, 7) => &netflix::NETFLIX,
        (2, 29) => &play::MOVIES,
        (2, 56) => &vimeo::VIMEO,
        (2, 62) => &dailymotion::DAILYMOTION,
        (2, 74) => &bookmyshow::BOOKMYSHOW,
        (2, 84) => &sonyliv::SONYLIV,
        (3, 14) => &audible::AUDIBLE,
        (3, 30) => &play::BOOKS,
        (3, 33) => &kobo::KOBO,
        (4, 16) => &botapi::BOT_API,
        (4, 17) => &mtproto::MTPROTO,
        (5, 39) => &urban::URBAN,
        (5, 52) => &emojipedia::EMOJIPEDIA,
        (5, 60) => &knowyourmeme::KNOW_YOUR_MEME,
        (6, 27) => &googleimages::GOOGLE_IMAGES,
        (6, 28) => &play::STORE,
        (6, 64) => &sitesearch::SITE_SEARCH,
        (6, 76) => &appstore::APP_STORE,
        (8, 46) => &translit::MALAYALAM,
        (8, 47) => &translit::HINDI,
        (8, 48) => &translit::TAMIL,
        (9, 80) => &debug::DEBUG,
        (10, 11) => &cve::CVE,
        (10, 72) => &devto::DEVTO,
        (11, 1) => &coub::V2,
        (11, 2) => &coub::TRACKS,
        (11, 3) => &coub::ARTISTS,
        (11, 32) => &coub::COUB,
        (11, 35) => &giphy::GIPHY,
        (11, 43) => &tenor::TENOR,
        (11, 44) => &klipy::KLIPY,
        _ => return None,
    };
    Some(site)
}

/// Percent-encodes text like JavaScript's `encodeURIComponent`.
pub fn encode(text: &str) -> String {
    super::letmebot::encode_component(text)
}

/// [`encode`], with spaces as `+` for HTML form query strings.
pub fn encode_form(text: &str) -> String {
    encode(text).replace("%20", "+")
}

/// The first JSON value (object or array) that starts after `marker` in `html`, such as the data a page embeds in a
/// `<script>` tag. Trailing text after the value is ignored.
pub fn script_json(html: &str, marker: &str) -> Option<serde_json::Value> {
    let after = &html[html.find(marker)? + marker.len()..];
    let start = after.find(['{', '['])?;
    serde_json::Deserializer::from_str(&after[start..]).into_iter::<serde_json::Value>().next()?.ok()
}

/// The text a Next.js page streams in its `self.__next_f.push([1, "…"])` scripts, decoded and joined in order. The
/// data the page renders sits in it as plain JSON, ready for [`script_json`].
pub fn flight(html: &str) -> String {
    const PUSH: &str = "self.__next_f.push(";
    let mut text = String::new();
    for (at, _) in html.match_indices(PUSH) {
        let rest = &html[at + PUSH.len()..];
        if let Some(Ok((1, chunk))) = serde_json::Deserializer::from_str(rest).into_iter::<(u8, String)>().next() {
            text.push_str(&chunk);
        }
    }
    text
}
