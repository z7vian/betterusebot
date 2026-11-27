use betterusebot::core::answer::{Answer, Content, Preview};
use betterusebot::core::providers::audible::AUDIBLE;
use betterusebot::core::providers::kobo::KOBO;
use betterusebot::core::providers::{Ctx, Failure, Response, Site, Step};

const AUDIBLE_HELLO: &str = include_str!("fixtures/audible/hello.json");
const AUDIBLE_EMPTY: &str = include_str!("fixtures/audible/empty.json");
const KOBO_SEARCH: &str = include_str!("fixtures/kobo/search.html");

fn ctx<'a>(query: &'a str, offset: &'a str, region: &'a str) -> Ctx<'a> {
    Ctx { query, offset, key: None, region }
}

fn ok(body: &str) -> Response {
    Response { status: 200, headers: Vec::new(), body: body.as_bytes().to_vec() }
}

fn url_of(step: Step) -> String {
    match step {
        Step::Next { request, .. } => request.url,
        other => panic!("not a request: {other:?}"),
    }
}

fn done(step: Step) -> Answer {
    match step {
        Step::Done(answer) => answer,
        other => panic!("not done: {other:?}"),
    }
}

fn html(content: &Content) -> &str {
    match content {
        Content::Text(post) => &post.html,
        other => panic!("not text: {other:?}"),
    }
}

#[test]
fn audible_asks_the_store_of_the_region_for_the_page() {
    assert_eq!(
        url_of(AUDIBLE.start(&ctx("hello world", "", "in"))),
        "https://api.audible.in/1.0/catalog/products?keywords=hello%20world&num_results=10&page=0\
         &response_groups=contributors,media,product_attrs,rating"
    );
    let url = url_of(AUDIBLE.start(&ctx("hello", "3", "us")));
    assert!(url.starts_with("https://api.audible.com/1.0/catalog/products?keywords=hello&"));
    assert!(url.contains("&page=3&"));
    assert!(url_of(AUDIBLE.start(&ctx("hello", "x", "de"))).contains("api.audible.com"));
}

#[test]
fn audible_results_carry_title_details_and_links() {
    let answer = done(AUDIBLE.step(&ctx("hello", "", "in"), "", &ok(AUDIBLE_HELLO)));
    assert_eq!(answer.button.as_deref(), Some("Found 2 results for 'hello' query"));
    assert_eq!(answer.next_offset, None);
    assert_eq!(answer.results.len(), 2);

    let first = &answer.results[0];
    assert_eq!(first.id, "0 B0DNRQ257T");
    assert_eq!(first.title, "Hello Quarterback ");
    assert_eq!(first.url.as_deref(), Some("https://audible.in/pd/B0DNRQ257T"));
    assert_eq!(first.thumb.as_deref(), Some("https://m.media-amazon.com/images/I/51-tpMOdtSL._SL500_.jpg"));
    assert_eq!(first.description.as_deref(), Some("Release Date: 2024-11-25\nWritten by: Kelsie Hoss"));

    let second = &answer.results[1];
    assert_eq!(second.id, "1 B0FWCK4NDQ");
    assert_eq!(
        second.description.as_deref(),
        Some("Release Date: 2026-05-07\n📊 Rating: 4.4 / 5 (36 ratings) (6 reviews)\nWritten by: Elizabeth Strout")
    );
    assert_eq!(
        html(&second.content),
        "<b><a href=\"https://audible.in/pd/B0FWCK4NDQ\">The Things &lt;We&gt; Never Say</a></b> \n\
         <blockquote expandable>Release Date: 2026-05-07\n📊 Rating: 4.4 / 5 (36 ratings) (6 reviews)\n\
         Written by: <a href=\"https://audible.in/author/B000AP9A6K\">Elizabeth Strout</a>  \
         Narrated by: Robert Petkoff</blockquote>"
    );
    let Content::Text(post) = &second.content else { unreachable!() };
    assert_eq!(post.preview, Preview::Url("https://audible.in/pd/B0FWCK4NDQ".to_owned()));
}

#[test]
fn audible_uses_the_com_store_outside_india() {
    let answer = done(AUDIBLE.step(&ctx("hello", "", "us"), "", &ok(AUDIBLE_HELLO)));
    assert_eq!(answer.results[0].url.as_deref(), Some("https://audible.com/pd/B0DNRQ257T"));
}

#[test]
fn audible_pages_while_full_pages_remain() {
    let product = r#"{"asin":"A1","title":"T"}"#;
    let products = [product; 10].join(",");
    let body = format!(r#"{{"products":[{products}],"total_results":25}}"#);
    let first = done(AUDIBLE.step(&ctx("q", "", "in"), "", &ok(&body)));
    assert_eq!(first.next_offset.as_deref(), Some("1"));
    assert_eq!(first.results.len(), 10);
    let second = done(AUDIBLE.step(&ctx("q", "1", "in"), "", &ok(&body)));
    assert_eq!(second.next_offset.as_deref(), Some("2"));
    let last = done(AUDIBLE.step(&ctx("q", "2", "in"), "", &ok(&body)));
    assert_eq!(last.next_offset, None);
}

#[test]
fn audible_no_hits_is_an_empty_answer() {
    let answer = done(AUDIBLE.step(&ctx("zxqv", "", "in"), "", &ok(AUDIBLE_EMPTY)));
    assert!(answer.results.is_empty());
    assert_eq!(answer.button.as_deref(), Some("Found 0 results for 'zxqv' query"));
    assert_eq!(answer.next_offset, None);
}

#[test]
fn audible_bad_shapes_and_statuses_fail() {
    let c = ctx("q", "", "in");
    assert_eq!(AUDIBLE.step(&c, "", &ok("<html></html>")), Step::Fail(Failure::Changed));
    assert_eq!(AUDIBLE.step(&c, "", &ok(r#"{"products":{"a":1}}"#)), Step::Fail(Failure::Changed));
    for (status, failure) in [(429, Failure::RateLimited), (403, Failure::Blocked), (400, Failure::Changed)] {
        let response = Response { status, ..Response::default() };
        assert_eq!(AUDIBLE.step(&c, "", &response), Step::Fail(failure));
    }
}

#[test]
fn kobo_asks_for_the_one_based_page_in_the_store() {
    assert_eq!(
        url_of(KOBO.start(&ctx("hello world", "", "us"))),
        "https://www.kobo.com/us/en/search?query=hello+world&pageNumber=1"
    );
    assert_eq!(
        url_of(KOBO.start(&ctx("hello", "4", "gb"))),
        "https://www.kobo.com/gb/en/search?query=hello&pageNumber=5"
    );
    assert!(url_of(KOBO.start(&ctx("hello", "", "xx"))).starts_with("https://www.kobo.com/us/en/"));
}

#[test]
fn kobo_reads_books_and_audiobooks_from_the_embedded_data() {
    let answer = done(KOBO.step(&ctx("hello", "", "us"), "", &ok(KOBO_SEARCH)));
    assert_eq!(answer.button.as_deref(), Some("Found 2 results for 'hello' query"));
    assert_eq!(answer.next_offset.as_deref(), Some("1"));
    assert_eq!(answer.results.len(), 2);

    let audio = &answer.results[0];
    assert_eq!(audio.id, "0 hello-single-dad-1");
    assert_eq!(audio.title, "Hello Single Dad ");
    assert_eq!(audio.url.as_deref(), Some("https://www.kobo.com/us/en/audiobook/hello-single-dad-1"));
    assert_eq!(
        audio.thumb.as_deref(),
        Some(
            "https://cdn.kobo.com/book-images/10fcd1e4-921f-4f18-9c6b-1afe2496e447/353/569/90/False/\
             hello-single-dad-1.jpg"
        )
    );
    assert_eq!(
        audio.description.as_deref(),
        Some(
            "Release Date: 2022-09-20\n📊 Rating: 4.4 / 5 (58 ratings)\nSeries: Hello #1\nPrice: USD 14.99\n\
             Written by: Kelsie Hoss  Narrated by: Allyson Voller, Luke Welland"
        )
    );

    let book = &answer.results[1];
    assert_eq!(book.url.as_deref(), Some("https://www.kobo.com/us/en/ebook/hello-trouble-1"));
    assert!(html(&book.content).starts_with(
        "<b><a href=\"https://www.kobo.com/us/en/ebook/hello-trouble-1\">Hello Trouble</a></b> \n\
         <blockquote expandable>Release Date: 2025-06-26\n"
    ));
    assert!(!html(&book.content).contains("Narrated"));
}

#[test]
fn kobo_last_page_has_no_next_offset() {
    let answer = done(KOBO.step(&ctx("hello", "197", "us"), "", &ok(KOBO_SEARCH)));
    assert_eq!(answer.next_offset, None);
}

#[test]
fn kobo_bad_shapes_and_statuses_fail() {
    let c = ctx("q", "", "us");
    assert_eq!(KOBO.step(&c, "", &ok("<html>no data</html>")), Step::Fail(Failure::Changed));
    let wrong = r#"<script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{}}}</script>"#;
    assert_eq!(KOBO.step(&c, "", &ok(wrong)), Step::Fail(Failure::Changed));
    for (status, failure) in [(429, Failure::RateLimited), (403, Failure::Blocked)] {
        let response = Response { status, ..Response::default() };
        assert_eq!(KOBO.step(&c, "", &response), Step::Fail(failure));
    }
}
