use betterusebot::core::answer::{Answer, Article, Content, Preview};
use betterusebot::core::providers::cve::CVE;
use betterusebot::core::providers::debug::{self, DEBUG};
use betterusebot::core::providers::devto::DEVTO;
use betterusebot::core::providers::{Ctx, Failure, Method, Response, Site, Step};
use betterusebot::core::screen::{Action, Button};

const CVE_WEB: &str = include_str!("fixtures/cve/web.json");
const CVE_SYNTAX: &str = include_str!("fixtures/cve/syntax_error.json");
const CVE_WINDOW: &str = include_str!("fixtures/cve/window_error.json");
const CVE_EMPTY: &str = include_str!("fixtures/cve/empty.json");
const CVE_CIRCL: &str = include_str!("fixtures/cve/circl.json");
const DEVTO_RUST: &str = include_str!("fixtures/devto/rust.json");
const DEVTO_EMPTY: &str = include_str!("fixtures/devto/empty.json");

fn ctx<'a>(query: &'a str, offset: &'a str) -> Ctx<'a> {
    Ctx { query, offset, key: None, region: "in" }
}

fn reply(status: u16, body: &str) -> Response {
    Response { status, body: body.as_bytes().to_vec(), ..Response::default() }
}

fn done(step: Step) -> Answer {
    match step {
        Step::Done(answer) => answer,
        other => panic!("not done: {other:?}"),
    }
}

fn rich(article: &Article) -> &str {
    match &article.content {
        Content::Rich { source, markdown: false } => source,
        other => panic!("not a rich result: {other:?}"),
    }
}

fn text(article: &Article) -> (&str, &Preview) {
    match &article.content {
        Content::Text(post) => (&post.html, &post.preview),
        other => panic!("not a text result: {other:?}"),
    }
}

fn button_urls(row: &[Button]) -> Vec<(&str, &str)> {
    row.iter()
        .map(|b| match &b.action {
            Action::Url(url) => (b.text.as_str(), url.as_str()),
            other => panic!("not a url button: {other:?}"),
        })
        .collect()
}

#[test]
fn cve_request_escapes_the_query_and_pages_by_offset() {
    let Step::Next { request, carry } = CVE.start(&ctx("c++ (heap", "20")) else { panic!("no request") };
    assert_eq!(carry, "");
    assert_eq!(request.method, Method::Post);
    assert_eq!(request.url, "https://search.cve.org/webSearch");
    assert_eq!(request.keep_secs, 60);
    let body: serde_json::Value = serde_json::from_slice(request.body.as_deref().unwrap()).unwrap();
    assert_eq!(body["query"], r"c\+\+ \(heap");
    assert_eq!(body["from"], 20);
    assert_eq!(body["size"], 10);
    assert_eq!(body["sort"]["property"], "cveId");
    assert_eq!(body["sort"]["order"], "desc");
}

#[test]
fn cve_offset_stays_inside_the_search_window() {
    let Step::Next { request, .. } = CVE.start(&ctx("python", "99999")) else { panic!("no request") };
    let body: serde_json::Value = serde_json::from_slice(request.body.as_deref().unwrap()).unwrap();
    assert_eq!(body["from"], 9990);
}

#[test]
fn cve_page_becomes_cards_with_reference_buttons() {
    let answer = done(CVE.step(&ctx("python", ""), "", &reply(200, CVE_WEB)));
    assert_eq!(answer.button.as_deref(), Some("Displaying 3 / 3107 results for 'python'"));
    assert_eq!(answer.next_offset.as_deref(), Some("10"));
    assert_eq!(answer.results.len(), 3);

    let first = &answer.results[0];
    assert_eq!(first.id, "0 0 CVE-2026-97845");
    assert_eq!(first.title, "Uncontrolled recursion vulnerability in QXmlSimpleReader…");
    assert!(first.description.as_deref().unwrap().ends_with('…'));
    assert!(first.description.as_deref().unwrap().chars().count() <= 113);
    assert_eq!(first.url.as_deref(), Some("https://www.cve.org/CVERecord?id=CVE-2026-97845"));
    assert!(rich(first).starts_with(
        "<h1>🚨 <a href=\"https://www.cve.org/CVERecord?id=CVE-2026-97845\">Uncontrolled recursion vulnerability in \
         QXmlSimpleReader XML parsing impacts Qt</a></h1><h3>Description</h3><p>An uncontrolled recursion"
    ));
    assert_eq!(first.rows.len(), 2);
    assert_eq!(
        button_urls(&first.rows[0]),
        [
            ("🔗 Reference 1", "https://www.qt.io/security-advisories?search=CVE-2026-97845"),
            ("🔗 Reference 2", "https://codereview.qt-project.org/c/qt/qt5compat/+/771290"),
            ("🔗 Reference 3", "https://codereview.qt-project.org/c/qt/qt5compat/+/774512"),
        ]
    );
    assert_eq!(button_urls(&first.rows[1]), [("🔗 Reference 4", "https://example.org/fourth")]);

    let second = &answer.results[1];
    assert_eq!(second.id, "0 1 CVE-2026-97699");
    assert_eq!(second.title, "Short <b>title</b>");
    assert_eq!(second.description.as_deref(), Some("Mistune is a Python Markdown parser."));
    assert_eq!(
        rich(second),
        "<h1>🚨 <a href=\"https://www.cve.org/CVERecord?id=CVE-2026-97699\">Short &lt;b&gt;title&lt;/b&gt;</a></h1>\
         <h3>Description</h3><p>Mistune is a Python Markdown parser.</p>"
    );
    assert_eq!(second.rows.len(), 1);
}

#[test]
fn cve_without_a_title_uses_its_id() {
    let answer = done(CVE.step(&ctx("python", ""), "", &reply(200, CVE_WEB)));
    let old = &answer.results[2];
    assert_eq!(old.title, "CVE-2012-1109");
    assert!(old.rows.is_empty());
}

#[test]
fn cve_last_page_has_no_next_offset_and_ids_carry_the_offset() {
    let answer = done(CVE.step(&ctx("python", "3100"), "", &reply(200, CVE_WEB)));
    assert_eq!(answer.next_offset, None);
    assert_eq!(answer.results[1].id, "3100 1 CVE-2026-97699");
    assert_eq!(answer.button.as_deref(), Some("Displaying 3103 / 3107 results for 'python'"));
}

#[test]
fn cve_no_hits_is_an_empty_answer() {
    let answer = done(CVE.step(&ctx("zzz", ""), "", &reply(200, CVE_EMPTY)));
    assert!(answer.results.is_empty());
    assert_eq!(answer.next_offset, None);
    assert_eq!(answer.button.as_deref(), Some("Displaying 0 / 0 results for 'zzz'"));
}

#[test]
fn cve_falls_back_to_circl_when_the_official_search_fails() {
    for response in
        [reply(400, CVE_SYNTAX), reply(200, CVE_SYNTAX), reply(400, CVE_WINDOW), reply(403, ""), reply(200, "<html>")]
    {
        let Step::Next { request, carry } = CVE.step(&ctx("c++", "20"), "", &response) else {
            panic!("no fallback for {response:?}");
        };
        assert_eq!(carry, "circl");
        assert_eq!(request.method, Method::Get);
        assert_eq!(
            request.url,
            "https://cve.circl.lu/api/vulnerability/?query=c%2B%2B&per_page=10&page=3&source=cvelistv5"
        );
    }
}

#[test]
fn cve_rate_limit_does_not_fall_back() {
    assert_eq!(CVE.step(&ctx("python", ""), "", &reply(429, "")), Step::Fail(Failure::RateLimited));
}

#[test]
fn cve_fallback_page_parses_circl_records() {
    let answer = done(CVE.step(&ctx("python", ""), "circl", &reply(200, CVE_CIRCL)));
    assert_eq!(answer.results.len(), 2);
    assert_eq!(answer.next_offset, None);
    assert_eq!(answer.button.as_deref(), Some("Displaying 2 results for 'python'"));
    assert_eq!(answer.results[0].id, "0 0 CVE-2026-135941");
    assert!(answer.results[0].title.starts_with("WordPress Booking Activities plugin <= 1.19.5"));
    assert_eq!(answer.results[1].title, "CVE-2012-1109");
}

#[test]
fn cve_fallback_with_a_full_page_offers_the_next() {
    let record = r#"{"cveMetadata":{"cveId":"CVE-2020-0001"},"containers":{"cna":{"title":"t"}}}"#;
    let body = format!("[{}]", [record; 10].join(","));
    let answer = done(CVE.step(&ctx("x", "10"), "circl", &reply(200, &body)));
    assert_eq!(answer.results.len(), 10);
    assert_eq!(answer.next_offset.as_deref(), Some("20"));
}

#[test]
fn cve_fallback_failures_end_the_search() {
    assert_eq!(CVE.step(&ctx("x", ""), "circl", &reply(200, CVE_WEB)), Step::Fail(Failure::Changed));
    assert_eq!(CVE.step(&ctx("x", ""), "circl", &reply(500, "")), Step::Fail(Failure::Changed));
    assert_eq!(CVE.step(&ctx("x", ""), "circl", &reply(429, "")), Step::Fail(Failure::RateLimited));
}

fn devto_item(id: u64) -> serde_json::Value {
    serde_json::json!({
        "id": id, "title": format!("t{id}"), "url": format!("https://dev.to/u/t{id}"), "tag_list": [],
        "user": {"name": "n"}
    })
}

#[test]
fn devto_request_pages_by_offset() {
    let Step::Next { request, .. } = DEVTO.start(&ctx("rust async", "")) else { panic!("no request") };
    assert_eq!(request.method, Method::Get);
    assert_eq!(request.url, "https://dev.to/api/articles/search?q=rust%20async&per_page=10&page=1");
    let Step::Next { request, .. } = DEVTO.start(&ctx("rust", "20")) else { panic!("no request") };
    assert_eq!(request.url, "https://dev.to/api/articles/search?q=rust&per_page=10&page=3");
}

#[test]
fn devto_articles_become_link_posts_with_jpeg_thumbs() {
    let answer = done(DEVTO.step(&ctx("rust", ""), "", &reply(200, DEVTO_RUST)));
    assert_eq!(answer.button.as_deref(), Some("Displaying 2 results for 'rust'"));
    assert_eq!(answer.next_offset, None);
    assert_eq!(answer.results.len(), 2);

    let first = &answer.results[0];
    let url = "https://dev.to/copyleftdev/before-you-trust-the-canary-plant-a-bug-1k5a";
    assert_eq!(first.id, "devto_5126732");
    assert_eq!(first.title, "Before You Trust the Canary, Plant a Bug");
    assert_eq!(first.url.as_deref(), Some(url));
    assert_eq!(
        first.description.as_deref(),
        Some("Part 2 of The Art of the Canary in the Age of AI. Still no new agent results. This one is...")
    );
    assert_eq!(
        first.thumb.as_deref(),
        Some(
            "https://media2.dev.to/dynamic/image/width=320,height=160,fit=cover,gravity=auto,format=jpg/\
             https%3A%2F%2Fi.ytimg.com%2Fvi%2Frmre7WVyYr4%2Fmaxresdefault.jpg"
        )
    );
    let (html, preview) = text(first);
    assert_eq!(
        html,
        format!(
            "<b><a href=\"{url}\">Before You Trust the Canary, Plant a Bug</a></b>\nPart 2 of The Art of the Canary in \
             the Age of AI. Still no new agent results. This one is...\n\nby Don Johnson · Nov 26 · 10 min read · \
             #ai #testing #rust #programming"
        )
    );
    assert_eq!(preview, &Preview::Url(url.to_owned()));
}

#[test]
fn devto_without_a_cover_uses_the_social_image_and_escapes_text() {
    let answer = done(DEVTO.step(&ctx("os", ""), "", &reply(200, DEVTO_RUST)));
    let second = &answer.results[1];
    assert_eq!(second.id, "devto_5131295");
    assert_eq!(
        second.thumb.as_deref(),
        Some(
            "https://media2.dev.to/dynamic/image/width=320,height=160,fit=cover,gravity=auto,format=jpg/\
             https%3A%2F%2Fdev-to-uploads.s3.us-east-2.amazonaws.com%2Fuploads%2Farticles%2Fancxcprueej6oyji3yww.png"
        )
    );
    let (html, _) = text(second);
    assert_eq!(
        html,
        "<b><a href=\"https://dev.to/cloudwerx/how-i-built-my-own-os-942\">How I built &lt;my&gt; own OS</a></b>\n\
         I run my own operating system now.\n\nby CLOUDWERX LAB · Nov 27 · 30 min read · #ai #linux"
    );
}

#[test]
fn devto_full_page_offers_the_next_offset() {
    let items: Vec<_> = (1..=10).map(devto_item).collect();
    let body = serde_json::Value::Array(items).to_string();
    assert_eq!(done(DEVTO.step(&ctx("x", ""), "", &reply(200, &body))).next_offset.as_deref(), Some("10"));
    assert_eq!(done(DEVTO.step(&ctx("x", "10"), "", &reply(200, &body))).next_offset.as_deref(), Some("20"));
    let article = &done(DEVTO.step(&ctx("x", ""), "", &reply(200, &body))).results[0];
    assert_eq!(article.thumb, None);
    assert_eq!(article.description, None);
}

#[test]
fn devto_empty_and_broken_responses() {
    let answer = done(DEVTO.step(&ctx("zzz", ""), "", &reply(200, DEVTO_EMPTY)));
    assert!(answer.results.is_empty());
    assert_eq!(answer.button.as_deref(), Some("Displaying 0 results for 'zzz'"));
    assert_eq!(DEVTO.step(&ctx("x", ""), "", &reply(200, r#"{"error":"x"}"#)), Step::Fail(Failure::Changed));
    assert_eq!(DEVTO.step(&ctx("x", ""), "", &reply(404, "")), Step::Fail(Failure::Changed));
    assert_eq!(DEVTO.step(&ctx("x", ""), "", &reply(429, "")), Step::Fail(Failure::RateLimited));
    assert_eq!(DEVTO.step(&ctx("x", ""), "", &reply(403, "")), Step::Fail(Failure::Blocked));
}

fn inspect(query: &str) -> Article {
    let mut answer = debug::answer(query);
    assert_eq!(answer.results.len(), 1, "no result for {query}");
    answer.results.remove(0)
}

fn html_of(query: &str) -> String {
    text(&inspect(query)).0.to_owned()
}

#[test]
fn debug_start_is_offline() {
    let answer = done(DEBUG.start(&ctx("https://t.me/durov", "")));
    assert_eq!(answer.results.len(), 1);
    assert_eq!(answer.results[0].id, "debug_link");
}

#[test]
fn debug_ignores_anything_that_is_not_a_telegram_link() {
    for query in ["hello", "https://example.com/durov", "@ab", "https://t.me/", "https://t.me/a", "tg://"] {
        let answer = debug::answer(query);
        assert!(answer.results.is_empty(), "{query}");
        assert_eq!(answer.button.as_deref(), Some("Send a t.me or tg:// link"));
    }
}

#[test]
fn debug_public_username() {
    let article = inspect("https://t.me/durov");
    assert_eq!(article.title, "Public username");
    assert_eq!(article.description.as_deref(), Some("@durov"));
    assert_eq!(
        text(&article).0,
        "<b>Public username</b>\n<b>Username</b>: <code>@durov</code>\n<b>t.me form</b>: <code>https://t.me/durov</code>\n\
         <b>tg:// form</b>: <code>tg://resolve?domain=durov</code>"
    );
    assert_eq!(inspect("@durov").title, "Public username");
    assert_eq!(inspect("T.ME/durov").title, "Public username");
    assert_eq!(inspect("http://www.telegram.dog/durov").title, "Public username");
    assert!(html_of("https://t.me/s/durov").contains("<b>Web preview</b>: <code>yes</code>"));
}

#[test]
fn debug_bot_start() {
    let article = inspect("https://t.me/example_bot?start=a%20b");
    assert_eq!(article.title, "Bot start link");
    let html = text(&article).0.to_owned();
    assert!(html.contains("<b>Start parameter</b>: <code>a b</code>"));
    assert!(html.contains("<code>https://t.me/example_bot?start=a%20b</code>"));
    assert!(html.contains("<code>tg://resolve?domain=example_bot&amp;start=a%20b</code>"));
    assert_eq!(inspect("https://t.me/example_bot?startgroup").title, "Add bot to group link");
    assert_eq!(inspect("https://t.me/example_bot").title, "Bot username");
}

#[test]
fn debug_messages() {
    let html = html_of("https://t.me/durov/123?comment=5&single");
    assert!(html.starts_with("<b>Message link</b>"));
    assert!(html.contains("<b>Message id</b>: <code>123</code>"));
    assert!(html.contains("<b>Single message of an album</b>: <code>yes</code>"));
    assert!(html.contains("<code>https://t.me/durov/123?comment=5&amp;single</code>"));
    assert!(html.contains("<code>tg://resolve?domain=durov&amp;post=123&amp;comment=5&amp;single</code>"));

    let html = html_of("https://t.me/forumchat/7/99");
    assert!(html.starts_with("<b>Message in a forum topic</b>"));
    assert!(html.contains("<b>Thread</b>: <code>7</code>"));
    assert!(html.contains("<code>tg://resolve?domain=forumchat&amp;post=99&amp;thread=7</code>"));

    let html = html_of("tg://resolve?domain=durov&post=7");
    assert!(html.starts_with("<b>Message link</b>"));
    assert!(html.contains("<code>https://t.me/durov/7</code>"));
}

#[test]
fn debug_private_channel_messages() {
    let html = html_of("https://t.me/c/1234567890/55");
    assert!(html.starts_with("<b>Private channel or group message</b>"));
    assert!(html.contains("<b>Bot API chat id</b>: <code>-1001234567890</code>"));
    assert!(html.contains("<code>tg://privatepost?channel=1234567890&amp;post=55</code>"));
    let html = html_of("https://t.me/c/1234567890/7/55");
    assert!(html.contains("<b>Thread</b>: <code>7</code>"));
    assert!(html.contains("<code>tg://privatepost?channel=1234567890&amp;post=55&amp;thread=7</code>"));
    assert!(html_of("tg://privatepost?channel=42&post=9").contains("<code>https://t.me/c/42/9</code>"));
}

#[test]
fn debug_invites_phones_and_folders() {
    let html = html_of("https://t.me/+AbCdEfGh1234");
    assert!(html.starts_with("<b>Chat invite link</b>"));
    assert!(html.contains("<code>tg://join?invite=AbCdEfGh1234</code>"));
    assert_eq!(inspect("https://t.me/joinchat/AbCdEf").title, "Chat invite link");
    assert!(html_of("tg://join?invite=abc").contains("<code>https://t.me/+abc</code>"));
    let html = html_of("https://t.me/+393012345678");
    assert!(html.starts_with("<b>Phone number link</b>"));
    assert!(html.contains("<b>Phone</b>: <code>+393012345678</code>"));
    assert!(html_of("https://t.me/addlist/XyZ12").contains("<code>tg://addlist?slug=XyZ12</code>"));
}

#[test]
fn debug_sets_stories_and_apps() {
    let html = html_of("t.me/addstickers/Animals");
    assert!(html.starts_with("<b>Sticker set</b>"));
    assert!(html.contains("<code>tg://addstickers?set=Animals</code>"));
    assert_eq!(inspect("https://t.me/addemoji/Fire").title, "Custom emoji set");
    assert_eq!(inspect("https://t.me/durov/s/5").title, "Story link");
    let html = html_of("https://t.me/examplebot/shop?startapp=x1");
    assert!(html.starts_with("<b>Direct Mini App link</b>"));
    assert!(html.contains("<code>tg://resolve?domain=examplebot&amp;appname=shop&amp;startapp=x1</code>"));
    assert!(html_of("https://t.me/durov?boost").contains("<code>tg://boost?domain=durov</code>"));
}

#[test]
fn debug_proxies() {
    let html = html_of("tg://proxy?server=1.2.3.4&port=443&secret=ee00");
    assert!(html.starts_with("<b>MTProxy link</b>"));
    assert!(html.contains("<b>Server</b>: <code>1.2.3.4</code>"));
    assert!(html.contains("<code>https://t.me/proxy?server=1.2.3.4&amp;port=443&amp;secret=ee00</code>"));
    let html = html_of("https://t.me/socks?server=h.example&port=1080&user=u&pass=p");
    assert!(html.starts_with("<b>SOCKS5 proxy link</b>"));
    assert!(html.contains("<b>Password</b>: <code>p</code>"));
}

#[test]
fn debug_decodes_and_escapes_values() {
    let html = html_of("tg://msg_url?url=https%3A%2F%2Fa.b%2F%3Fx%3D1&text=<hi>&nbsp");
    assert!(html.starts_with("<b>Share link</b>"));
    assert!(html.contains("<b>URL to share</b>: <code>https://a.b/?x=1</code>"));
    assert!(html.contains("<b>Text</b>: <code>&lt;hi&gt;</code>"));
}

#[test]
fn debug_other_tg_links_list_their_parameters() {
    let html = html_of("tg://user?id=777");
    assert!(html.starts_with("<b>User by id</b>"));
    assert!(!html.contains("t.me form"));
    let html = html_of("tg://settings?x=1");
    assert!(html.starts_with("<b>tg://settings link</b>"));
    assert!(html.contains("<b>x</b>: <code>1</code>"));
}
