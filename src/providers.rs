//! Runs a web provider: the key check, the cache, then its requests, all inside one time budget. Also lets a user's
//! newer inline query cancel their older search.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use tokio::task::AbortHandle;

use crate::State;
use crate::cache::Key;
use crate::core::answer::Answer;
use crate::core::catalog::{self, CategoryId, ProviderId};
use crate::core::providers::{self, Ctx, Failure, MAX_RESULTS, Site, Step};
use crate::core::settings;
use crate::fetch::Fetch;

/// The whole time one search may take, across all its requests. Telegram drops answers after about 10 s.
pub const BUDGET: Duration = Duration::from_secs(6);
/// Most requests one search may send.
pub const MAX_REQUESTS: usize = 4;
/// Most characters of the button text Telegram takes.
const BUTTON_CHARS: usize = 64;

/// The answer of a web provider for `query`; a failure gives no results and says why in the button.
pub async fn search(state: &State, category: CategoryId, provider: ProviderId, query: &str, offset: &str) -> Answer {
    let Some(site) = providers::site(category, provider) else {
        return settings::unavailable(category, provider);
    };
    let name = catalog::provider(category, provider).map_or("This provider", |p| p.name);
    let query = query.trim();
    if query.is_empty() {
        return button(format!("{name}: Enter Query"));
    }
    let (site, key) = match site.key() {
        Some(env) => match (state.config.key(env), site.fallback()) {
            (Some(key), _) => (site, Some(key)),
            (None, Some(keyless)) if state.config.scrapers() => (keyless, None),
            (None, _) => return failed(name, site, Failure::NoKey),
        },
        None => (site, None),
    };
    let cached = Key { category, provider, query: query.to_owned(), offset: offset.to_owned() };
    if let Some(answer) = state.cache.get(&cached, Instant::now()) {
        return answer;
    }
    let ctx = Ctx { query, offset, key, region: &state.config.region };
    let fresh = async {
        match run(&state.fetch, site, &ctx).await {
            Ok(mut answer) => {
                answer.results.truncate(MAX_RESULTS);
                (answer, false)
            }
            Err(failure) => {
                eprintln!("{name}: {failure:?}");
                (failed(name, site, failure), true)
            }
        }
    };
    state.cache.share(cached, fresh).await
}

/// Sends the site's requests until it is done, at most [`MAX_REQUESTS`] of them within [`BUDGET`].
async fn run(fetch: &Fetch, site: &dyn Site, ctx: &Ctx<'_>) -> Result<Answer, Failure> {
    let deadline = Instant::now() + BUDGET;
    let steps = async {
        let mut step = site.start(ctx);
        let mut sent = 0;
        loop {
            match step {
                Step::Done(answer) => return Ok(answer),
                Step::Fail(failure) => return Err(failure),
                Step::Next { request, carry } => {
                    if sent == MAX_REQUESTS {
                        return Err(Failure::Changed);
                    }
                    sent += 1;
                    let response = fetch.send(&request, deadline.saturating_duration_since(Instant::now())).await?;
                    step = site.step(ctx, &carry, &response);
                }
            }
        }
    };
    tokio::time::timeout(BUDGET, steps).await.unwrap_or(Err(Failure::Timeout))
}

/// No results; `<provider>: <status>` in the button.
pub fn failed(name: &str, site: &dyn Site, failure: Failure) -> Answer {
    button(format!("{name}: {}", site.status(failure)))
}

/// An answer with no results and `text` in the button, cut to what Telegram takes.
pub fn button(text: String) -> Answer {
    let text = match text.char_indices().nth(BUTTON_CHARS) {
        Some((end, _)) => text[..end].to_owned(),
        None => text,
    };
    Answer { button: Some(text), ..Answer::default() }
}

/// The running search of each user, so a newer inline query cancels the older one.
#[derive(Default)]
pub struct Searches {
    next: AtomicU64,
    running: Mutex<HashMap<i64, (u64, AbortHandle)>>,
}

impl Searches {
    /// Runs `search` for `user`, cancelling their older one. `None` when a newer query cancelled this one.
    pub async fn latest<F>(&self, user: i64, search: F) -> Option<Answer>
    where
        F: Future<Output = Answer> + Send + 'static,
    {
        let task = tokio::spawn(search);
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let older = self.lock().insert(user, (id, task.abort_handle()));
        if let Some((_, older)) = older {
            older.abort();
        }
        let answer = task.await.ok();
        let mut running = self.lock();
        if running.get(&user).is_some_and(|(current, _)| *current == id) {
            running.remove(&user);
        }
        answer
    }

    /// Cancels the running search of `user`, whose newer query was answered at once.
    pub fn cancel(&self, user: i64) {
        let older = self.lock().remove(&user);
        if let Some((_, older)) = older {
            older.abort();
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<i64, (u64, AbortHandle)>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
