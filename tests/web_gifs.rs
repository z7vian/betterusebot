use betterusebot::core::answer::{Answer, Content};
use betterusebot::core::providers::giphy::GIPHY;
use betterusebot::core::providers::klipy::KLIPY;
use betterusebot::core::providers::tenor::TENOR;
use betterusebot::core::providers::{Ctx, Failure, Response, Site, Step};

fn ctx<'a>(query: &'a str, offset: &'a str, key: Option<&'a str>) -> Ctx<'a> {
    Ctx { query, offset, key, region: "in" }
}

fn ok(body: &str) -> Response {
    Response { status: 200, headers: Vec::new(), body: body.as_bytes().to_vec() }
}

fn done(step: Step) -> Answer {
    match step {
        Step::Done(answer) => answer,
        other => panic!("not done: {other:?}"),
    }
}

fn url_of(step: Step) -> String {
    match step {
        Step::Next { request, .. } => request.url,
        other => panic!("no request: {other:?}"),
    }
}

#[test]
fn giphy_needs_its_key() {
    assert_eq!(GIPHY.start(&ctx("hello", "", None)), Step::Fail(Failure::NoKey));
    assert_eq!(GIPHY.key(), Some("GIPHY_KEY"));
}

#[test]
fn giphy_asks_for_the_page_at_the_offset() {
    let url = url_of(GIPHY.start(&ctx("hello cats", "20", Some("k"))));
    assert!(url.starts_with("https://api.giphy.com/v1/gifs/search?api_key=k&q=hello%20cats&limit=10&offset=20"));
}

#[test]
fn giphy_parses_results() {
    let c = ctx("hello", "", Some("k"));
    let answer = done(GIPHY.step(&c, "", &ok(include_str!("fixtures/giphy/search.json"))));
    assert_eq!(answer.results.len(), 1);
    let gif = &answer.results[0];
    assert_eq!(gif.id, "xT9IgG50Fb7Mi0prBC");
    assert_eq!(gif.title, "Tom Hanks Hello GIF");
    assert!(gif.thumb.as_deref().is_some_and(|t| t.ends_with("480w_s.jpg")));
    assert!(
        matches!(&gif.content, Content::Mpeg4Gif { url, width: 400, height: 200, .. } if url.ends_with("giphy.mp4"))
    );
    assert_eq!(answer.next_offset.as_deref(), Some("2"));
    assert_eq!(answer.button.as_deref(), Some("Displaying 1 / 500 results for 'hello'"));
}

#[test]
fn giphy_failures() {
    let c = ctx("hello", "", Some("k"));
    assert_eq!(GIPHY.step(&c, "", &ok("{\"x\":1}")), Step::Fail(Failure::Changed));
    let limited = Response { status: 429, ..Response::default() };
    assert_eq!(GIPHY.step(&c, "", &limited), Step::Fail(Failure::RateLimited));
    let denied = Response { status: 403, ..Response::default() };
    assert_eq!(GIPHY.step(&c, "", &denied), Step::Fail(Failure::Blocked));
}

#[test]
fn klipy_needs_its_key() {
    assert_eq!(KLIPY.start(&ctx("hello", "", None)), Step::Fail(Failure::NoKey));
    assert_eq!(KLIPY.key(), Some("KLIPY_KEY"));
}

#[test]
fn klipy_asks_for_the_page() {
    let url = url_of(KLIPY.start(&ctx("hello", "3", Some("k"))));
    assert!(url.starts_with("https://api.klipy.com/api/v1/k/gifs/search?q=hello&page=3&per_page=10"));
}

#[test]
fn klipy_parses_results_and_skips_ads() {
    let c = ctx("hello", "", Some("k"));
    let answer = done(KLIPY.step(&c, "", &ok(include_str!("fixtures/klipy/search.json"))));
    assert_eq!(answer.results.len(), 1);
    let gif = &answer.results[0];
    assert_eq!(gif.id, "8041071659142944");
    assert_eq!(gif.title, "Hello");
    assert!(gif.thumb.as_deref().is_some_and(|t| t.ends_with("cGfi4U83.jpg")));
    assert!(
        matches!(&gif.content, Content::Mpeg4Gif { url, width: 498, height: 498, .. } if url.ends_with("MCCBoQlZ.mp4"))
    );
    assert_eq!(answer.next_offset.as_deref(), Some("2"));
}

#[test]
fn klipy_failures() {
    let c = ctx("hello", "", Some("k"));
    assert_eq!(KLIPY.step(&c, "", &ok("[]")), Step::Fail(Failure::Changed));
    let limited = Response { status: 429, ..Response::default() };
    assert_eq!(KLIPY.step(&c, "", &limited), Step::Fail(Failure::RateLimited));
}

#[test]
fn tenor_searches_the_page_slug() {
    let url = url_of(TENOR.start(&ctx("Hello  Cats", "", None)));
    assert_eq!(url, "https://tenor.com/search/hello-cats-gifs");
}

#[test]
fn tenor_parses_the_embedded_data() {
    let c = ctx("hello", "", None);
    let answer = done(TENOR.step(&c, "", &ok(include_str!("fixtures/tenor/search.html"))));
    assert_eq!(answer.results.len(), 1);
    let gif = &answer.results[0];
    assert_eq!(gif.id, "11249423921160715390");
    assert_eq!(gif.title, "Hey Cat GIF");
    assert!(gif.description.as_deref().is_some_and(|d| d.contains("white cat")));
    assert!(gif.thumb.as_deref().is_some_and(|t| t.ends_with("hey-cat.png")));
    assert!(
        matches!(&gif.content, Content::Mpeg4Gif { url, width: 498, height: 372, .. } if url.ends_with("hey-cat.mp4"))
    );
    assert_eq!(answer.next_offset, None);
}

#[test]
fn tenor_failures() {
    let c = ctx("hello", "", None);
    assert_eq!(TENOR.step(&c, "", &ok("<html></html>")), Step::Fail(Failure::Changed));
    let bad = "<script id=\"store-cache\" type=\"text/x-cache\">{\"universal\":{}}</script>";
    assert_eq!(TENOR.step(&c, "", &ok(bad)), Step::Fail(Failure::Changed));
}
