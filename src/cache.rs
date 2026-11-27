//! Answers already given, so repeated keystrokes and pages cost no new requests; and searches in flight, so identical
//! concurrent ones share one run.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::OnceCell;

use crate::core::answer::Answer;
use crate::core::catalog::{CategoryId, ProviderId};

/// How long a found answer is reused.
pub const TTL: Duration = Duration::from_secs(10 * 60);
/// How long a failure is reused, so a site that is down gets no request per keystroke.
pub const FAILURE_TTL: Duration = Duration::from_secs(30);
/// Most answers kept; the oldest goes first.
pub const CAPACITY: usize = 2000;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub category: CategoryId,
    pub provider: ProviderId,
    pub query: String,
    pub offset: String,
}

pub struct Cache {
    ttl: Duration,
    failure_ttl: Duration,
    capacity: usize,
    entries: Mutex<HashMap<Key, Entry>>,
    flights: Mutex<HashMap<Key, Arc<OnceCell<Answer>>>>,
}

struct Entry {
    stored: Instant,
    until: Instant,
    answer: Answer,
}

impl Default for Cache {
    fn default() -> Cache {
        Cache::new(TTL, FAILURE_TTL, CAPACITY)
    }
}

impl Cache {
    pub fn new(ttl: Duration, failure_ttl: Duration, capacity: usize) -> Cache {
        Cache { ttl, failure_ttl, capacity, entries: Mutex::default(), flights: Mutex::default() }
    }

    /// The answer stored for `key`, unless it expired by `now`.
    pub fn get(&self, key: &Key, now: Instant) -> Option<Answer> {
        let entries = lock(&self.entries);
        entries.get(key).filter(|entry| entry.until > now).map(|entry| entry.answer.clone())
    }

    /// Stores `answer` for `key` at `now`; a `failed` one expires sooner. A full cache drops expired answers, then
    /// the oldest.
    pub fn put(&self, key: Key, answer: Answer, failed: bool, now: Instant) {
        let ttl = if failed { self.failure_ttl } else { self.ttl };
        let mut entries = lock(&self.entries);
        if !entries.contains_key(&key) && entries.len() >= self.capacity {
            entries.retain(|_, entry| entry.until > now);
            while entries.len() >= self.capacity {
                let Some(oldest) = entries.iter().min_by_key(|(_, entry)| entry.stored).map(|(k, _)| k.clone()) else {
                    break;
                };
                entries.remove(&oldest);
            }
        }
        if self.capacity > 0 {
            entries.insert(key, Entry { stored: now, until: now + ttl, answer });
        }
    }

    /// How many answers are stored, expired ones included until they are dropped.
    pub fn len(&self) -> usize {
        lock(&self.entries).len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Runs `search` for `key` unless an identical search is already running, in which case its answer is shared.
    /// The answer is stored; `search` returns it with whether it is a failure. If the running search is dropped, a
    /// waiting one takes over.
    pub async fn share<F>(&self, key: Key, search: F) -> Answer
    where
        F: Future<Output = (Answer, bool)>,
    {
        let flight = Flight::join(self, key);
        let key = &flight.key;
        let init = || async move {
            let (answer, failed) = search.await;
            self.put(key.clone(), answer.clone(), failed, Instant::now());
            answer
        };
        flight.cell.get_or_init(init).await.clone()
    }

    /// How many searches are running.
    pub fn flights(&self) -> usize {
        lock(&self.flights).len()
    }
}

/// One caller's share of a running search; the last one out removes it.
struct Flight<'a> {
    cache: &'a Cache,
    key: Key,
    cell: Arc<OnceCell<Answer>>,
}

impl Flight<'_> {
    fn join(cache: &Cache, key: Key) -> Flight<'_> {
        let mut flights = lock(&cache.flights);
        let cell = Arc::clone(flights.entry(key.clone()).or_default());
        Flight { cache, key, cell }
    }
}

impl Drop for Flight<'_> {
    fn drop(&mut self) {
        let mut flights = lock(&self.cache.flights);
        // Two holders: the map and this caller, so nobody else waits on it.
        let last = flights.get(&self.key).is_some_and(|cell| Arc::ptr_eq(cell, &self.cell))
            && Arc::strong_count(&self.cell) <= 2;
        if last {
            flights.remove(&self.key);
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
