use betterusebot::core::answer::{Content, Preview};
use betterusebot::core::providers::appstore::APP_STORE;
use betterusebot::core::providers::googleimages::GOOGLE_IMAGES;
use betterusebot::core::providers::sitesearch::SITE_SEARCH;
use betterusebot::core::providers::{Ctx, Failure, Response, Site, Step};

fn ctx<'a>(query: &'a str, key: Option<&'a str>) -> Ctx<'a> {
    Ctx { query, offset: "", key, region: "in" }
}

fn reply(status: u16, body: &str) -> Response {
    Response { status, headers: Vec::new(), body: body.as_bytes().to_vec() }
}

fn done(step: Step) -> betterusebot::core::answer::Answer {
    match step {
        Step::Done(answer) => answer,
        other => panic!("expected an answer, got {other:?}"),
    }
}

#[test]
fn google_images_builds_a_keyed_request() {
    assert_eq!(GOOGLE_IMAGES.key(), Some("SERPAPI_KEY"));
    assert_eq!(GOOGLE_IMAGES.start(&ctx("a b", None)), Step::Fail(Failure::NoKey));
    let Step::Next { request, .. } = GOOGLE_IMAGES.start(&ctx("a b", Some("k"))) else { panic!("no request") };
    assert_eq!(request.url, "https://serpapi.com/search.json?engine=google_images&q=a%20b&gl=in&hl=en&ijn=0&api_key=k");
    assert!(request.keep_secs >= 3600);
}

#[test]
fn google_images_keeps_jpeg_candidates() {
    let body = include_str!("fixtures/googleimages/hello.json");
    let answer = done(GOOGLE_IMAGES.step(&ctx("hello", Some("k")), "", &reply(200, body)));
    let ids: Vec<&str> = answer.results.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, ["0 0", "2 0"]);
    let first = &answer.results[0];
    assert_eq!(first.title.chars().count(), 48);
    assert!(first.title.ends_with('…'));
    assert!(first.description.as_deref().unwrap().starts_with("12 Long-Lasting"));
    assert_eq!(first.thumb.as_deref(), Some("https://serpapi.com/searches/69592803/images/e60ab271.jpeg"));
    let Content::Photo { url, caption } = &first.content else { panic!("not a photo") };
    assert!(url.starts_with("https://hips.hearstapps.com/"));
    assert!(caption.is_none());
    assert_eq!(answer.button.as_deref(), Some("Found 2 results for 'hello' query"));
    assert_eq!(answer.next_offset, None);
}

#[test]
fn google_images_failures() {
    let c = ctx("hello", Some("k"));
    assert_eq!(GOOGLE_IMAGES.step(&c, "", &reply(200, "<html>")), Step::Fail(Failure::Changed));
    assert_eq!(GOOGLE_IMAGES.step(&c, "", &reply(200, "{\"images_results\":5}")), Step::Fail(Failure::Changed));
    assert_eq!(GOOGLE_IMAGES.step(&c, "", &reply(429, "{}")), Step::Fail(Failure::RateLimited));
    assert_eq!(GOOGLE_IMAGES.step(&c, "", &reply(401, "{}")), Step::Fail(Failure::Blocked));
}

#[test]
fn site_search_builds_a_keyed_request() {
    assert_eq!(SITE_SEARCH.key(), Some("GOOGLE_API_KEY"));
    assert_eq!(SITE_SEARCH.start(&ctx("taylor", None)), Step::Fail(Failure::NoKey));
    let Step::Next { request, .. } = SITE_SEARCH.start(&ctx("taylor swift", Some("k"))) else { panic!("no request") };
    assert_eq!(
        request.url,
        "https://kgsearch.googleapis.com/v1/entities:search?query=taylor%20swift&key=k&limit=10&languages=en"
    );
}

#[test]
fn site_search_reads_entities() {
    let body = include_str!("fixtures/sitesearch/taylor.json");
    let answer = done(SITE_SEARCH.step(&ctx("taylor", Some("k")), "", &reply(200, body)));
    assert_eq!(answer.results.len(), 2);
    let first = &answer.results[0];
    assert_eq!(first.id, "0 kg:/m/0dl567");
    assert_eq!(first.title, "Taylor Swift");
    assert_eq!(first.description.as_deref(), Some("Singer-songwriter"));
    assert!(first.thumb.as_deref().unwrap().starts_with("https://t1.gstatic.com/"));
    let Content::Text(post) = &first.content else { panic!("not text") };
    assert_eq!(
        post.html,
        "<b><a href=\"http://en.wikipedia.org/wiki/Taylor_Swift\">Taylor Swift</a></b> \n<blockquote expandable>Taylor \
         Alison Swift is an American singer-songwriter &amp; actress.</blockquote>"
    );
    assert_eq!(post.preview, Preview::Url("http://en.wikipedia.org/wiki/Taylor_Swift".to_owned()));
    let second = &answer.results[1];
    let Content::Text(post) = &second.content else { panic!("not text") };
    assert_eq!(post.html, "<b>Bare &lt;Entity&gt;</b> \n<blockquote expandable>A thing</blockquote>");
    assert_eq!(post.preview, Preview::Off);
    assert_eq!(answer.button.as_deref(), Some("Found 2 results for 'taylor' query"));
}

#[test]
fn site_search_failures() {
    let c = ctx("x", Some("k"));
    let error = include_str!("fixtures/sitesearch/error.json");
    assert_eq!(SITE_SEARCH.step(&c, "", &reply(403, error)), Step::Fail(Failure::Blocked));
    assert_eq!(SITE_SEARCH.step(&c, "", &reply(200, error)), Step::Fail(Failure::Changed));
    assert_eq!(SITE_SEARCH.step(&c, "", &reply(200, "nope")), Step::Fail(Failure::Changed));
    assert_eq!(SITE_SEARCH.step(&c, "", &reply(429, "")), Step::Fail(Failure::RateLimited));
    let empty = done(SITE_SEARCH.step(&c, "", &reply(200, "{\"@type\":\"ItemList\"}")));
    assert!(empty.results.is_empty());
}

#[test]
fn app_store_uses_the_region() {
    assert_eq!(APP_STORE.key(), None);
    let Step::Next { request, .. } = APP_STORE.start(&ctx("hello world", None)) else { panic!("no request") };
    assert_eq!(request.url, "https://itunes.apple.com/search?term=hello%20world&entity=software&country=in&limit=25");
}

#[test]
fn app_store_reads_apps() {
    let body = include_str!("fixtures/appstore/hello.json");
    let answer = done(APP_STORE.step(&ctx("hello", None), "", &reply(200, body)));
    assert_eq!(answer.results.len(), 2);
    let first = &answer.results[0];
    assert_eq!(first.id, "1079611662");
    assert_eq!(first.title, "Hello: Discover New People");
    assert_eq!(first.description.as_deref(), Some("Hello Entertainment SH.P.K. · ★ 2.6 (5) · Free · Lifestyle"));
    assert!(first.thumb.as_deref().unwrap().ends_with("100x100bb.jpg"));
    assert_eq!(first.url.as_deref(), Some("https://apps.apple.com/us/app/hello-discover-new-people/id1079611662"));
    let Content::Text(post) = &first.content else { panic!("not text") };
    assert!(post.html.starts_with(
        "<b><a href=\"https://apps.apple.com/us/app/hello-discover-new-people/id1079611662\">Hello: Discover New \
         People</a></b> \n<blockquote expandable>Hello Entertainment SH.P.K."
    ));
    assert!(post.html.ends_with("A &amp; B &lt;3</blockquote>"));
    assert_eq!(post.preview, Preview::Auto);
    assert_eq!(answer.results[1].description.as_deref(), Some("tinyBuild LLC · ★ 4.0 (135239) · Free · Games"));
    assert_eq!(answer.button.as_deref(), Some("Found 2 results for 'hello' query"));
}

#[test]
fn app_store_failures() {
    let c = ctx("x", None);
    assert_eq!(APP_STORE.step(&c, "", &reply(200, "{\"resultCount\":0}")), Step::Fail(Failure::Changed));
    assert_eq!(APP_STORE.step(&c, "", &reply(200, "<html>")), Step::Fail(Failure::Changed));
    assert_eq!(APP_STORE.step(&c, "", &reply(403, "")), Step::Fail(Failure::Blocked));
    assert_eq!(APP_STORE.step(&c, "", &reply(429, "")), Step::Fail(Failure::RateLimited));
    let none = done(APP_STORE.step(&c, "", &reply(200, "{\"resultCount\":0,\"results\":[]}")));
    assert!(none.results.is_empty());
}
