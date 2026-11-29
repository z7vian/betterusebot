use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use betterusebot::cache::{CAPACITY, Cache, FAILURE_TTL, Key, TTL};
use betterusebot::config::Config;
use betterusebot::core::answer::Answer;
use betterusebot::fetch::retry_after;
use betterusebot::providers::{self, Searches};

fn key(query: &str) -> Key {
    Key { category: 11, provider: 35, query: query.to_owned(), offset: String::new() }
}

fn answer(button: &str) -> Answer {
    Answer { button: Some(button.to_owned()), ..Answer::default() }
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

#[test]
fn answers_last_ten_minutes_and_failures_thirty_seconds() {
    assert_eq!((TTL, FAILURE_TTL, CAPACITY), (secs(600), secs(30), 2000));
    let cache = Cache::default();
    let start = Instant::now();
    cache.put(key("cats"), answer("found"), false, start);
    cache.put(key("dogs"), answer("down"), true, start);
    assert_eq!(cache.get(&key("cats"), start + secs(599)), Some(answer("found")));
    assert_eq!(cache.get(&key("cats"), start + secs(600)), None);
    assert_eq!(cache.get(&key("dogs"), start + secs(29)), Some(answer("down")));
    assert_eq!(cache.get(&key("dogs"), start + secs(30)), None);
    assert_eq!(cache.get(&key("birds"), start), None);
}

#[test]
fn the_page_and_the_provider_are_part_of_the_key() {
    let cache = Cache::default();
    let start = Instant::now();
    cache.put(key("cats"), answer("page one"), false, start);
    let next = Key { offset: "10".to_owned(), ..key("cats") };
    let other = Key { provider: 44, ..key("cats") };
    assert_eq!(cache.get(&next, start), None);
    assert_eq!(cache.get(&other, start), None);
    cache.put(next.clone(), answer("page two"), false, start);
    assert_eq!(cache.get(&next, start), Some(answer("page two")));
    assert_eq!(cache.get(&key("cats"), start), Some(answer("page one")));
}

#[test]
fn a_full_cache_drops_the_oldest_answer() {
    let cache = Cache::new(TTL, FAILURE_TTL, 3);
    let start = Instant::now();
    for (i, query) in (0..).zip(["a", "b", "c", "d"]) {
        cache.put(key(query), answer(query), false, start + secs(i));
    }
    assert_eq!(cache.len(), 3);
    let now = start + secs(4);
    assert_eq!(cache.get(&key("a"), now), None);
    for query in ["b", "c", "d"] {
        assert_eq!(cache.get(&key(query), now), Some(answer(query)));
    }
    cache.put(key("b"), answer("b again"), false, now);
    assert_eq!(cache.len(), 3);
    assert_eq!(cache.get(&key("c"), now), Some(answer("c")));
    assert_eq!(cache.get(&key("b"), now), Some(answer("b again")));
}

#[test]
fn a_full_cache_drops_expired_answers_before_live_ones() {
    let cache = Cache::new(TTL, FAILURE_TTL, 2);
    let start = Instant::now();
    cache.put(key("down"), answer("down"), true, start);
    cache.put(key("live"), answer("live"), false, start + secs(1));
    let later = start + secs(40);
    cache.put(key("new"), answer("new"), false, later);
    assert_eq!(cache.len(), 2);
    assert_eq!(cache.get(&key("live"), later), Some(answer("live")));
    assert_eq!(cache.get(&key("new"), later), Some(answer("new")));
}

#[tokio::test]
async fn identical_searches_at_once_share_one_run() {
    let cache = Cache::default();
    let runs = &AtomicUsize::new(0);
    let search = move || async move {
        runs.fetch_add(1, Ordering::SeqCst);
        tokio::task::yield_now().await;
        (answer("found"), false)
    };
    let (first, second) = tokio::join!(cache.share(key("cats"), search()), cache.share(key("cats"), search()));
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    assert_eq!((first, second), (answer("found"), answer("found")));
    assert_eq!(cache.flights(), 0);
    assert_eq!(cache.get(&key("cats"), Instant::now()), Some(answer("found")));
}

#[tokio::test]
async fn a_failure_is_kept_for_a_short_time_only() {
    let cache = Cache::default();
    let found = cache.share(key("cats"), async { (answer("down"), true) }).await;
    assert_eq!(found, answer("down"));
    assert_eq!(cache.get(&key("cats"), Instant::now()), Some(answer("down")));
    assert_eq!(cache.get(&key("cats"), Instant::now() + secs(31)), None);
}

#[tokio::test]
async fn a_newer_search_of_the_same_user_cancels_the_older_one() {
    let searches = Arc::new(Searches::default());
    let older = tokio::spawn({
        let searches = Arc::clone(&searches);
        async move { searches.latest(1, std::future::pending::<Answer>()).await }
    });
    for _ in 0..3 {
        tokio::task::yield_now().await;
    }
    assert_eq!(searches.latest(2, async { answer("other user") }).await, Some(answer("other user")));
    assert_eq!(searches.latest(1, async { answer("newer") }).await, Some(answer("newer")));
    assert_eq!(older.await.unwrap(), None);
}

#[test]
fn keys_are_read_from_the_file_and_the_environment_wins() {
    let file = "# keys\nGIPHY_KEY=\"abc\"\nVIMEO_TOKEN='tok'\nKLIPY_KEY=\n  SERPAPI_KEY = serp  \nnot a line\n";
    let environment = vec![("VIMEO_TOKEN".to_owned(), "env".to_owned()), ("GOOGLE_API_KEY".to_owned(), String::new())];
    let config = Config::new(file, environment);
    assert_eq!(config.key("GIPHY_KEY"), Some("abc"));
    assert_eq!(config.key("VIMEO_TOKEN"), Some("env"));
    assert_eq!(config.key("SERPAPI_KEY"), Some("serp"));
    assert_eq!(config.key("KLIPY_KEY"), None);
    assert_eq!(config.key("GOOGLE_API_KEY"), None);
    assert_eq!(config.key("GEN_API_KEY"), None);
    assert_eq!(config.need("GIPHY_KEY"), Ok("abc"));
    assert!(config.need("KLIPY_KEY").unwrap_err().contains("KLIPY_KEY"));
}

#[test]
fn the_region_is_lowercase_and_defaults_to_india() {
    assert_eq!(Config::new("", Vec::new()).region, "in");
    assert_eq!(Config::new("BOT_REGION=\n", Vec::new()).region, "in");
    assert_eq!(Config::new("BOT_REGION= US \n", Vec::new()).region, "us");
    let environment = vec![("BOT_REGION".to_owned(), "GB".to_owned())];
    assert_eq!(Config::new("BOT_REGION=us\n", environment).region, "gb");
}

#[test]
fn scrapers_stay_off_unless_switched_on() {
    assert!(!Config::new("", Vec::new()).scrapers());
    assert!(!Config::new("SCRAPERS=false\n", Vec::new()).scrapers());
    assert!(Config::new("SCRAPERS= true \n", Vec::new()).scrapers());
    let environment = vec![("SCRAPERS".to_owned(), "0".to_owned())];
    assert!(!Config::new("SCRAPERS=1\n", environment).scrapers());
}

#[test]
fn retry_after_takes_seconds_only() {
    assert_eq!(retry_after("120"), Some(secs(120)));
    assert_eq!(retry_after(" 5 "), Some(secs(5)));
    assert_eq!(retry_after("Wed, 21 Oct 2015 07:28:00 GMT"), None);
}

#[test]
fn the_status_button_is_cut_to_what_telegram_takes() {
    let long = providers::button("x".repeat(100));
    assert_eq!(long.button.as_deref().map(str::len), Some(64));
    let wide = providers::button("é".repeat(70));
    assert_eq!(wide.button.as_deref().map(|b| b.chars().count()), Some(64));
    let short = providers::button("Vimeo: not available yet".to_owned());
    assert_eq!(short, answer("Vimeo: not available yet"));
    assert!(short.results.is_empty());
}
