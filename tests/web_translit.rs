use betterusebot::core::answer::Content;
use betterusebot::core::providers::translit::{HINDI, MALAYALAM, TAMIL, parse};
use betterusebot::core::providers::{Ctx, Failure, Response, Site, Step};

const ML: &[u8] = include_bytes!("fixtures/translit/varnam_ml_hello.json");
const HI: &[u8] = include_bytes!("fixtures/translit/varnam_hi_hello.json");
const TA: &[u8] = include_bytes!("fixtures/translit/varnam_ta_vanakkam.json");

fn ctx(query: &str) -> Ctx<'_> {
    Ctx { query, offset: "", key: None, region: "in" }
}

fn ok(body: &[u8]) -> Response {
    Response { status: 200, headers: Vec::new(), body: body.to_vec() }
}

fn run(site: &dyn Site, query: &str, body: &[u8]) -> Step {
    let Step::Next { carry, .. } = site.start(&ctx(query)) else { panic!("no request") };
    site.step(&ctx(query), &carry, &ok(body))
}

#[test]
fn requests_use_the_language_code() {
    for (site, lang) in [(&MALAYALAM, "ml"), (&HINDI, "hi"), (&TAMIL, "ta")] {
        let Step::Next { request, .. } = site.start(&ctx("ente peru")) else { panic!("no request") };
        assert_eq!(request.url, format!("https://api.varnamproject.com/tl/{lang}/ente%20peru"));
    }
}

#[test]
fn malayalam_drops_repeats_and_keeps_order() {
    let Step::Done(answer) = run(&MALAYALAM, "hello", ML) else { panic!("not done") };
    assert_eq!(answer.results.len(), 8);
    assert_eq!(answer.results[0].title, "ഹെല്ലൊ");
    assert_eq!(answer.results[1].title, "ഹേല്ലൊ");
    assert_eq!(answer.results[0].id, "0 0");
    assert_eq!(answer.button.as_deref(), Some("'hello': 8 transliterations for 'hello'"));
    let Content::Text(post) = &answer.results[0].content else { panic!("not text") };
    assert_eq!(post.html, "<b>ഹെല്ലൊ</b>");
}

#[test]
fn hindi_collapses_to_one() {
    let Step::Done(answer) = run(&HINDI, "hello", HI) else { panic!("not done") };
    assert_eq!(answer.results.len(), 1);
}

#[test]
fn tamil_vanakkam() {
    let Step::Done(answer) = run(&TAMIL, "vanakkam", TA) else { panic!("not done") };
    let titles: Vec<_> = answer.results.iter().map(|a| a.title.as_str()).collect();
    assert_eq!(titles, ["வணக்கம்", "வநக்கம்", "வணக்கம்ஃ", "வணக்கம்ஐயா"]);
}

#[test]
fn bad_shapes_are_changed() {
    assert!(parse(b"<html>").is_none());
    assert!(parse(br#"{"success":false,"result":[]}"#).is_none());
    assert_eq!(run(&HINDI, "x", b"[]"), Step::Fail(Failure::Changed));
    assert_eq!(run(&HINDI, "x", br#"{"message":"error"}"#), Step::Fail(Failure::Changed));
}

#[test]
fn statuses_map_to_failures() {
    let Step::Next { carry, .. } = HINDI.start(&ctx("x")) else { panic!("no request") };
    for (status, failure) in [(429, Failure::RateLimited), (403, Failure::Blocked), (400, Failure::Changed)] {
        let response = Response { status, ..Response::default() };
        assert_eq!(HINDI.step(&ctx("x"), &carry, &response), Step::Fail(failure));
    }
}
