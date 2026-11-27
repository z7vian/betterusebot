use betterusebot::core::answer::{Answer, Content, Preview};
use betterusebot::core::providers::emojipedia::{self, EMOJIPEDIA};
use betterusebot::core::providers::knowyourmeme::KNOW_YOUR_MEME;
use betterusebot::core::providers::urban::{self, URBAN};
use betterusebot::core::providers::{Ctx, Failure, MAX_RESULTS, Response, Site, Step};

const HELLO: &[u8] = include_bytes!("fixtures/urban/autocomplete_extra_hello.json");
const EMPTY: &[u8] = include_bytes!("fixtures/urban/autocomplete_extra_empty.json");
const EMOJI_DATA: &str = include_str!("../src/core/providers/data/emoji.tsv");

fn ctx<'a>(query: &'a str, offset: &'a str) -> Ctx<'a> {
    Ctx { query, offset, key: None, region: "in" }
}

fn ok(body: &[u8]) -> Response {
    Response { status: 200, headers: Vec::new(), body: body.to_vec() }
}

fn done(step: Step) -> Answer {
    let Step::Done(answer) = step else { panic!("not done: {step:?}") };
    answer
}

fn post(answer: &Answer, index: usize) -> (&str, &Preview) {
    let Content::Text(post) = &answer.results[index].content else { panic!("text result expected") };
    (&post.html, &post.preview)
}

fn urban_answer(query: &str, body: &[u8]) -> Step {
    let Step::Next { carry, .. } = URBAN.start(&ctx(query, "")) else { panic!("no request") };
    URBAN.step(&ctx(query, ""), &carry, &ok(body))
}

fn emoji(query: &str, offset: &str) -> Answer {
    done(EMOJIPEDIA.start(&ctx(query, offset)))
}

fn titles(answer: &Answer) -> Vec<&str> {
    answer.results.iter().map(|a| a.title.as_str()).collect()
}

#[test]
fn urban_requests_the_autocomplete_endpoint() {
    let Step::Next { request, .. } = URBAN.start(&ctx("hello world", "")) else { panic!("no request") };
    assert_eq!(request.url, "https://api.urbandictionary.com/v0/autocomplete-extra?term=hello%20world");
    assert_eq!(request.keep_secs, 3 * 3600);
    assert!(request.body.is_none());
}

#[test]
fn urban_hello_gives_ten_results_in_order() {
    let answer = done(urban_answer("hello", HELLO));
    assert_eq!(answer.results.len(), 10);
    assert_eq!(answer.button.as_deref(), Some("Found 10 results for 'hello'"));
    assert_eq!(answer.next_offset, None);
    assert_eq!(titles(&answer)[..3], ["hello", "HEllO KittY", "hello there"]);
    assert_eq!(answer.results[0].id, "0 0");
    assert_eq!(answer.results[9].id, "9 0");
    assert_eq!(answer.results[0].description.as_deref(), Some("a greeting"));
}

#[test]
fn urban_posts_term_link_and_collapsed_preview() {
    let answer = done(urban_answer("hello", HELLO));
    let (html, preview) = post(&answer, 0);
    assert_eq!(
        html,
        "<b><a href=\"https://www.urbandictionary.com/define.php?term=hello\">hello</a></b>\n\
         <blockquote expandable>a greeting</blockquote>"
    );
    assert_eq!(*preview, Preview::Off);
    let (html, _) = post(&answer, 1);
    assert!(html.contains("term=HEllO%20KittY\">HEllO KittY</a>"));
}

#[test]
fn urban_escapes_text_but_keeps_the_description_raw() {
    let answer = done(urban_answer("hello", HELLO));
    let (html, _) = post(&answer, 5);
    assert!(html.ends_with("<blockquote expandable>Japanese English spelling of &quot;hello&quot;</blockquote>"));
    assert_eq!(answer.results[5].description.as_deref(), Some("Japanese English spelling of \"hello\""));
}

#[test]
fn urban_ids_are_unique() {
    let answer = done(urban_answer("hello", HELLO));
    let mut ids: Vec<_> = answer.results.iter().map(|a| a.id.clone()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), answer.results.len());
    assert!(ids.iter().all(|id| id.len() <= 64));
}

#[test]
fn urban_empty_reply_is_zero_results() {
    let answer = done(urban_answer("zzqqxxnotaword", EMPTY));
    assert!(answer.results.is_empty());
    assert_eq!(answer.button.as_deref(), Some("Found 0 results for 'zzqqxxnotaword'"));
}

#[test]
fn urban_skips_blank_terms_and_empty_previews() {
    let body = br#"{"results":[{"term":" ","preview":"x"},{"term":"yeet"}]}"#;
    let answer = done(urban_answer("y", body));
    assert_eq!(answer.results.len(), 1);
    let (html, _) = post(&answer, 0);
    assert!(html.ends_with("yeet</a></b>"));
    assert_eq!(answer.results[0].description, None);
}

#[test]
fn urban_long_queries_keep_the_button_short() {
    let query = "x".repeat(200);
    let answer = done(urban_answer(&query, EMPTY));
    assert!(answer.button.as_deref().is_some_and(|b| b.len() <= 64));
}

#[test]
fn urban_bad_shapes_are_changed() {
    assert!(urban::parse(b"<html>").is_none());
    assert!(urban::parse(b"[]").is_none());
    for body in [&b"<html>"[..], b"[]", br#"{"error":"x"}"#, br#"{"results":[{"preview":"x"}]}"#] {
        assert_eq!(urban_answer("x", body), Step::Fail(Failure::Changed));
    }
}

#[test]
fn urban_statuses_map_to_failures() {
    for (status, failure) in [(429, Failure::RateLimited), (403, Failure::Blocked), (500, Failure::Changed)] {
        let response = Response { status, ..Response::default() };
        assert_eq!(URBAN.step(&ctx("x", ""), "", &response), Step::Fail(failure));
    }
}

#[test]
fn know_your_meme_is_one_search_link() {
    let answer = done(KNOW_YOUR_MEME.start(&ctx("rick roll & more", "")));
    assert_eq!(answer.results.len(), 1);
    let url = "https://knowyourmeme.com/search?q=rick+roll+%26+more";
    let article = &answer.results[0];
    assert_eq!(article.url.as_deref(), Some(url));
    assert_eq!(article.title, "Know Your Meme");
    assert_eq!(article.description.as_deref(), Some("Search for rick roll & more"));
    let (html, preview) = post(&answer, 0);
    assert_eq!(*preview, Preview::Url(url.to_owned()));
    assert!(html.contains(&format!("<a href=\"{url}\">Know Your Meme</a>")));
    assert!(html.ends_with("Search for rick roll &amp; more</blockquote>"));
    assert_eq!(answer.button.as_deref(), Some("Found 1 result for 'rick roll & more'"));
    assert_eq!(answer.next_offset, None);
}

#[test]
fn know_your_meme_escapes_the_query_in_the_post() {
    let answer = done(KNOW_YOUR_MEME.start(&ctx("<b>\"x\"", "")));
    let (html, _) = post(&answer, 0);
    assert!(html.contains("Search for &lt;b&gt;&quot;x&quot;</blockquote>"));
    assert!(!html.contains("<b>\"x\""));
}

#[test]
fn know_your_meme_sends_no_request() {
    let response = ok(b"{}");
    assert_eq!(KNOW_YOUR_MEME.step(&ctx("x", ""), "", &response), Step::Fail(Failure::Changed));
}

#[test]
fn emoji_data_carries_the_unicode_notice_and_well_formed_rows() {
    assert!(EMOJI_DATA.starts_with("# "));
    assert!(EMOJI_DATA.contains("SPDX-License-Identifier: Unicode-3.0"));
    let rows: Vec<&str> = EMOJI_DATA.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    assert!(rows.len() > 1800);
    for row in rows {
        let columns: Vec<&str> = row.split('\t').collect();
        assert_eq!(columns.len(), 3, "{row}");
        assert!(!columns[0].is_empty() && !columns[1].is_empty() && !columns[2].is_empty(), "{row}");
    }
}

#[test]
fn emoji_hello_finds_the_greeting_emoji_first() {
    let answer = emoji("hello", "");
    assert_eq!(titles(&answer), ["👋 waving hand", "🫂 people hugging"]);
    assert_eq!(answer.button.as_deref(), Some("Found 2 results for 'hello'"));
    assert_eq!(answer.next_offset, None);
    assert!(answer.results[0].description.as_deref().is_some_and(|d| d.starts_with("bye, cya") && d.contains("hello")));
    assert_eq!(emoji("HELLO", "").results.len(), 2);
}

#[test]
fn emoji_posts_name_code_points_and_link() {
    let answer = emoji("waving hand", "");
    assert_eq!(answer.results[0].title, "👋 waving hand");
    let url = "https://emojipedia.org/waving-hand";
    assert_eq!(answer.results[0].url.as_deref(), Some(url));
    let (html, preview) = post(&answer, 0);
    assert_eq!(
        html,
        "👋 <b>waving hand</b>\nCode points: U+1F44B\n<a href=\"https://emojipedia.org/waving-hand\">Emojipedia</a>"
    );
    assert_eq!(*preview, Preview::Url(url.to_owned()));
}

#[test]
fn emoji_code_points_include_variation_selectors() {
    let answer = emoji("smiling face", "");
    let hit = answer.results.iter().position(|a| a.title == "☺\u{fe0f} smiling face").expect("smiling face");
    let (html, _) = post(&answer, hit);
    assert!(html.contains("Code points: U+263A U+FE0F"));
}

#[test]
fn emoji_exact_name_beats_keyword_beats_substring() {
    let answer = emoji("fire", "");
    let names = titles(&answer);
    assert_eq!(names[0], "🔥 fire");
    assert!(names.contains(&"🚒 fire engine"));
    let smile = emoji("smile", "");
    assert!(smile.results.len() >= 20);
    assert!(titles(&smile).contains(&"😀 grinning face"));
}

#[test]
fn emoji_words_may_come_in_any_order() {
    assert_eq!(emoji("red heart", "").results[0].title, "❤\u{fe0f} red heart");
    assert_eq!(emoji("heart red", "").results[0].title, "❤\u{fe0f} red heart");
}

#[test]
fn emoji_typed_as_the_query_finds_itself() {
    assert_eq!(titles(&emoji("👋", "")), ["👋 waving hand"]);
    assert_eq!(titles(&emoji("☺", "")), ["☺\u{fe0f} smiling face"]);
    assert_eq!(titles(&emoji("🇮🇳", "")), ["🇮🇳 flag: India"]);
}

#[test]
fn emoji_no_match_is_zero_results() {
    let answer = emoji("zzqqxx", "");
    assert!(answer.results.is_empty());
    assert_eq!(answer.button.as_deref(), Some("Found 0 results for 'zzqqxx'"));
    assert_eq!(answer.next_offset, None);
}

#[test]
fn emoji_pages_by_offset_without_repeats() {
    let first = emoji("face", "");
    assert_eq!(first.results.len(), MAX_RESULTS);
    assert_eq!(first.next_offset.as_deref(), Some("50"));
    let second = emoji("face", "50");
    assert_eq!(second.next_offset.as_deref(), Some("100"));
    let last = emoji("face", "150");
    assert!(!last.results.is_empty() && last.results.len() < MAX_RESULTS);
    assert_eq!(last.next_offset, None);
    assert!(emoji("face", "5000").results.is_empty());
    let total: usize = first.button.as_deref().and_then(|b| b.split_whitespace().nth(1)?.parse().ok()).expect("count");
    assert_eq!(total, 150 + last.results.len());

    let all = first.results.iter().chain(&second.results).chain(&last.results);
    let mut ids: Vec<_> = all.map(|a| a.id.as_str()).collect();
    let count = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), count);
    assert!(ids.iter().all(|id| id.len() <= 64));
}

#[test]
fn emoji_garbage_offset_starts_at_the_top() {
    assert_eq!(emoji("hello", "x").results.len(), 2);
}

#[test]
fn emoji_long_queries_keep_the_button_short() {
    let answer = emoji(&"x".repeat(200), "");
    assert!(answer.button.as_deref().is_some_and(|b| b.len() <= 64));
}

#[test]
fn emoji_slugs_follow_the_site_rule() {
    for (name, slug) in [
        ("waving hand", "waving-hand"),
        ("flag: India", "flag-india"),
        ("twelve o’clock", "twelve-oclock"),
        ("piñata", "pinata"),
        ("Japanese “here” button", "japanese-here-button"),
        ("flag: Côte d’Ivoire", "flag-cote-divoire"),
        ("flag: São Tomé & Príncipe", "flag-sao-tome-principe"),
        ("keycap: #", "keycap-number-sign"),
        ("keycap: *", "keycap-asterisk"),
        ("keycap: 10", "keycap-10"),
    ] {
        assert_eq!(emojipedia::slug(name), slug, "{name}");
    }
}

#[test]
fn emoji_never_requests_anything() {
    assert!(matches!(EMOJIPEDIA.start(&ctx("hello", "")), Step::Done(_)));
    assert_eq!(EMOJIPEDIA.step(&ctx("hello", ""), "", &ok(b"{}")), Step::Fail(Failure::Changed));
}
