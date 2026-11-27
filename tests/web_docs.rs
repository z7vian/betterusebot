#![allow(clippy::format_collect, clippy::format_push_string)]

use betterusebot::core::answer::{Answer, Content, Preview};
use betterusebot::core::providers::botapi::BOT_API;
use betterusebot::core::providers::mtproto::MTPROTO;
use betterusebot::core::providers::xkcd::XKCD;
use betterusebot::core::providers::{Ctx, Failure, Method, Response, Site, Step};

const BOTAPI_PAGE: &[u8] = include_bytes!("fixtures/botapi/page.html");
const MTPROTO_SCHEMA: &[u8] = include_bytes!("fixtures/mtproto/api.tl");
const XKCD_ARCHIVE: &[u8] = include_bytes!("fixtures/xkcd/archive.html");
const XKCD_WOODPECKER: &[u8] = include_bytes!("fixtures/xkcd/614.json");
const XKCD_CESIUM: &[u8] = include_bytes!("fixtures/xkcd/3329.json");

fn ctx<'a>(query: &'a str, offset: &'a str) -> Ctx<'a> {
    Ctx { query, offset, key: None, region: "in" }
}

fn reply(status: u16, body: &[u8]) -> Response {
    Response { status, body: body.to_vec(), ..Response::default() }
}

/// Runs the first request's step on `body`.
fn run(site: &dyn Site, query: &str, offset: &str, status: u16, body: &[u8]) -> Step {
    let ctx = ctx(query, offset);
    let Step::Next { carry, .. } = site.start(&ctx) else { panic!("a request is expected") };
    site.step(&ctx, &carry, &reply(status, body))
}

fn answer(site: &dyn Site, query: &str, offset: &str, body: &[u8]) -> Answer {
    match run(site, query, offset, 200, body) {
        Step::Done(answer) => answer,
        other => panic!("an answer is expected, got {other:?}"),
    }
}

fn ids(answer: &Answer) -> Vec<&str> {
    answer.results.iter().map(|a| a.id.as_str()).collect()
}

fn titles(answer: &Answer) -> Vec<&str> {
    answer.results.iter().map(|a| a.title.as_str()).collect()
}

fn html(answer: &Answer, at: usize) -> &str {
    let Content::Text(post) = &answer.results[at].content else { panic!("text result expected") };
    &post.html
}

fn preview(answer: &Answer, at: usize) -> &Preview {
    let Content::Text(post) = &answer.results[at].content else { panic!("text result expected") };
    &post.preview
}

fn button(answer: &Answer) -> &str {
    answer.button.as_deref().expect("button")
}

fn failure(site: &dyn Site, query: &str, status: u16, body: &[u8]) -> Failure {
    match run(site, query, "", status, body) {
        Step::Fail(failure) => failure,
        other => panic!("a failure is expected, got {other:?}"),
    }
}

/// `n` Bot API items `sendAA`, `sendAB`, … in the page's markup.
fn many_items(n: usize) -> String {
    let letters = |i: usize| {
        let (high, low) = (i / 26, i % 26);
        let letter = |n: usize| char::from(b'A' + u8::try_from(n).expect("a letter"));
        format!("{}{}", letter(high), letter(low))
    };
    (0..n)
        .map(|i| {
            let name = format!("send{}", letters(i));
            format!(
                "<h4><a class=\"anchor\" name=\"{}\" href=\"#x\"><i class=\"anchor-icon\"></i></a>{name}</h4>\n<p>Sends {name}.</p>\n",
                name.to_lowercase()
            )
        })
        .collect()
}

#[test]
fn bot_api_fetches_the_page_once_a_day() {
    let Step::Next { request, .. } = BOT_API.start(&ctx("sendMessage", "")) else { panic!("a request is expected") };
    assert_eq!(request.method, Method::Get);
    assert_eq!(request.url, "https://core.telegram.org/bots/api");
    assert_eq!(request.keep_secs, 86_400);
    assert_eq!(BOT_API.key(), None);
}

#[test]
fn bot_api_finds_methods_by_prefix_like_the_original() {
    let found = answer(&BOT_API, "sendMessage", "", BOTAPI_PAGE);
    assert_eq!(ids(&found), ["botapi method sendmessage", "botapi method sendmessagedraft"]);
    assert_eq!(titles(&found), ["sendMessage", "sendMessageDraft"]);
    assert_eq!(button(&found), "Bot API 10.5 November 22, 2026 Found 2 results for 'sendMessage'");
    assert_eq!(found.next_offset, None);

    let first = &found.results[0];
    let text = "Use this method to send text messages. On success, the sent Message is returned.";
    assert_eq!(first.description.as_deref(), Some(text));
    assert_eq!(first.url.as_deref(), Some("https://core.telegram.org/bots/api#sendmessage"));
    assert_eq!(first.thumb, None);
    assert_eq!(
        html(&found, 0),
        format!(
            "<b><a href=\"https://core.telegram.org/bots/api#sendmessage\">sendMessage</a></b>\n<blockquote \
             expandable>{text}</blockquote>"
        )
    );
    assert_eq!(*preview(&found, 0), Preview::Url("https://core.telegram.org/bots/api#sendmessage".to_owned()));
}

#[test]
fn bot_api_ranks_exact_before_prefix_before_inside_and_ignores_case() {
    let found = answer(&BOT_API, "MESSAGE", "", BOTAPI_PAGE);
    assert_eq!(titles(&found), ["Message", "sendMessage", "sendMessageDraft"]);
    assert_eq!(ids(&found)[0], "botapi type message");
    assert_eq!(button(&found), "Bot API 10.5 November 22, 2026 Found 3 results for 'MESSAGE'");

    let prefix = answer(&BOT_API, "get", "", BOTAPI_PAGE);
    assert_eq!(titles(&prefix), ["getMe"]);
}

#[test]
fn bot_api_decodes_entities_in_descriptions() {
    let found = answer(&BOT_API, "getme", "", BOTAPI_PAGE);
    let description = found.results[0].description.as_deref().expect("description");
    assert!(description.starts_with("A simple method for testing your bot's authentication token."));
    assert!(!description.contains("&#39;") && !description.contains("<a"));
}

#[test]
fn bot_api_has_no_results_for_unknown_names_and_skips_prose_headings() {
    let none = answer(&BOT_API, "hello", "", BOTAPI_PAGE);
    assert!(none.results.is_empty());
    assert_eq!(button(&none), "Bot API 10.5 November 22, 2026 Found 0 results for 'hello'");
    assert!(answer(&BOT_API, "sending", "", BOTAPI_PAGE).results.is_empty());
    assert!(answer(&BOT_API, "november", "", BOTAPI_PAGE).results.is_empty());
}

#[test]
fn bot_api_pages_beyond_fifty_results() {
    let page = many_items(120);
    let first = answer(&BOT_API, "send", "", page.as_bytes());
    assert_eq!(first.results.len(), 50);
    assert_eq!(first.next_offset.as_deref(), Some("50"));
    assert_eq!(button(&first), "Bot API Found 120 results for 'send'");

    let second = answer(&BOT_API, "send", "50", page.as_bytes());
    assert_eq!(second.results.len(), 50);
    assert_eq!(second.next_offset.as_deref(), Some("100"));
    let third = answer(&BOT_API, "send", "100", page.as_bytes());
    assert_eq!(third.results.len(), 20);
    assert_eq!(third.next_offset, None);

    let mut all: Vec<&str> = [&first, &second, &third].into_iter().flat_map(ids).collect();
    assert!(all.iter().all(|id| id.len() <= 64));
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), 120);
}

#[test]
fn bot_api_reports_a_page_it_cannot_read() {
    assert_eq!(failure(&BOT_API, "sendMessage", 200, b"<html><body>Maintenance</body></html>"), Failure::Changed);
    assert_eq!(failure(&BOT_API, "sendMessage", 200, b""), Failure::Changed);
    assert_eq!(failure(&BOT_API, "sendMessage", 429, b""), Failure::RateLimited);
    assert_eq!(failure(&BOT_API, "sendMessage", 403, b""), Failure::Blocked);
    assert_eq!(failure(&BOT_API, "sendMessage", 502, b""), Failure::Network);
}

#[test]
fn mtproto_fetches_the_desktop_schema_every_six_hours() {
    let Step::Next { request, .. } = MTPROTO.start(&ctx("messages.sendMessage", "")) else {
        panic!("a request is expected")
    };
    assert_eq!(
        request.url,
        "https://raw.githubusercontent.com/telegramdesktop/tdesktop/dev/Telegram/SourceFiles/mtproto/scheme/api.tl"
    );
    assert_eq!(request.keep_secs, 21_600);
    assert_eq!(MTPROTO.key(), None);
}

#[test]
fn mtproto_finds_a_method_by_its_full_or_short_name() {
    for query in ["messages.sendMessage", "sendMessage", "MESSAGES.SENDMESSAGE"] {
        let found = answer(&MTPROTO, query, "", MTPROTO_SCHEMA);
        assert_eq!(titles(&found)[0], "messages.sendMessage", "{query}");
    }
    let found = answer(&MTPROTO, "messages.sendMessage", "", MTPROTO_SCHEMA);
    assert_eq!(ids(&found), ["tl tdesktop method 0"]);
    assert_eq!(button(&found), "Layer 234: Found 1 results for 'messages.sendMessage'");
    let first = &found.results[0];
    assert_eq!(first.description.as_deref(), Some("messages.sendMessage#fef48f62 = Updates"));
    assert_eq!(first.url.as_deref(), Some("https://core.telegram.org/method/messages.sendMessage"));
    let text = html(&found, 0);
    assert!(text.starts_with(
        "<b><a href=\"https://core.telegram.org/method/messages.sendMessage\">messages.sendMessage</a></b>\n\
         <blockquote expandable>messages.sendMessage#fef48f62 flags:# no_webpage:flags.1?true"
    ));
    assert!(text.ends_with("rich_message:flags.23?InputRichMessage = Updates</blockquote>"));
    assert_eq!(*preview(&found, 0), Preview::Url("https://core.telegram.org/method/messages.sendMessage".to_owned()));
}

#[test]
fn mtproto_ranks_exact_before_prefix_before_inside() {
    let found = answer(&MTPROTO, "sendMessage", "", MTPROTO_SCHEMA);
    assert_eq!(titles(&found), ["messages.sendMessage", "bots.canSendMessage"]);
    assert_eq!(ids(&found), ["tl tdesktop method 0", "tl tdesktop method 1"]);
    assert_eq!(button(&found), "Layer 234: Found 2 results for 'sendMessage'");

    let by_namespace = answer(&MTPROTO, "messages.", "", MTPROTO_SCHEMA);
    assert_eq!(titles(&by_namespace), ["messages.sendMessage", "messages.getMessages"]);
}

#[test]
fn mtproto_searches_constructors_too_and_lists_methods_first() {
    let found = answer(&MTPROTO, "peer", "", MTPROTO_SCHEMA);
    assert_eq!(titles(&found), ["inputPeerUser"]);
    assert_eq!(ids(&found), ["tl tdesktop constructor 0"]);
    assert_eq!(found.results[0].description.as_deref(), Some("inputPeerUser#dde8a54c = InputPeer"));
    assert_eq!(found.results[0].url.as_deref(), Some("https://core.telegram.org/constructor/inputPeerUser"));

    let generic = answer(&MTPROTO, "vector", "", MTPROTO_SCHEMA);
    assert_eq!(generic.results[0].description.as_deref(), Some("vector#1cb5c415 = Vector t"));

    let schema =
        "a.get#1 = X;\nget#2 = X;\n---functions---\nb.get#3 = X;\nget#4 = X;\n---types---\ngetter#5 = X;\n// LAYER 9\n";
    let mixed = answer(&MTPROTO, "get", "", schema.as_bytes());
    assert_eq!(titles(&mixed), ["b.get", "get", "a.get", "get", "getter"]);
    assert_eq!(
        ids(&mixed),
        [
            "tl tdesktop method 0",
            "tl tdesktop method 1",
            "tl tdesktop constructor 2",
            "tl tdesktop constructor 3",
            "tl tdesktop constructor 4"
        ]
    );
    assert_eq!(button(&mixed), "Layer 9: Found 5 results for 'get'");
}

#[test]
fn mtproto_has_no_results_for_unknown_names() {
    let none = answer(&MTPROTO, "hello", "", MTPROTO_SCHEMA);
    assert!(none.results.is_empty());
    assert_eq!(button(&none), "Layer 234: Found 0 results for 'hello'");
}

#[test]
fn mtproto_pages_and_keeps_ids_short() {
    let mut schema = String::from("---functions---\n");
    for i in 0..130 {
        schema.push_str(&format!("very.long.namespace.with.a.long.method.name.number.{i:03}#{i:x} = Bool;\n"));
    }
    let first = answer(&MTPROTO, "method", "", schema.as_bytes());
    assert_eq!(first.results.len(), 50);
    assert_eq!(first.next_offset.as_deref(), Some("50"));
    assert_eq!(button(&first), "Found 130 results for 'method'");
    let last = answer(&MTPROTO, "method", "100", schema.as_bytes());
    assert_eq!(last.results.len(), 30);
    assert_eq!(last.next_offset, None);
    assert_eq!(last.results[0].id, "tl tdesktop method 100");
    assert!(first.results.iter().chain(&last.results).all(|a| a.id.len() <= 64));
}

#[test]
fn mtproto_reports_a_file_it_cannot_read() {
    assert_eq!(failure(&MTPROTO, "x", 200, b"<html>Not Found</html>"), Failure::Changed);
    assert_eq!(failure(&MTPROTO, "x", 200, b"// LAYER 234\n"), Failure::Changed);
    assert_eq!(failure(&MTPROTO, "x", 404, b"404: Not Found"), Failure::Changed);
    assert_eq!(failure(&MTPROTO, "x", 429, b""), Failure::RateLimited);
    assert_eq!(failure(&MTPROTO, "x", 503, b""), Failure::Network);
}

#[test]
fn xkcd_opens_a_numbered_comic() {
    for query in ["614", "#614", "0614"] {
        let Step::Next { request, .. } = XKCD.start(&ctx(query, "")) else { panic!("a request is expected") };
        assert_eq!(request.url, "https://xkcd.com/614/info.0.json", "{query}");
        assert_eq!(request.keep_secs, 2_592_000);
    }

    let found = answer(&XKCD, "614", "", XKCD_WOODPECKER);
    assert_eq!(ids(&found), ["xkcd 614"]);
    assert_eq!(titles(&found), ["#614: Woodpecker"]);
    assert_eq!(button(&found), "XKCD '614' Found 1 results");
    let article = &found.results[0];
    assert_eq!(article.thumb.as_deref(), Some("https://imgs.xkcd.com/comics/woodpecker.png"));
    assert_eq!(article.url.as_deref(), Some("https://xkcd.com/614/"));
    assert!(article.description.as_deref().expect("alt").starts_with("If you don't have an extension cord"));
    assert!(html(&found, 0).starts_with(
        "<b><a href=\"https://xkcd.com/614/\">#614: Woodpecker</a></b>\n<blockquote expandable>If you don't have an extension cord"
    ));
    assert!(html(&found, 0).ends_with("Right?</blockquote>"));
    assert_eq!(*preview(&found, 0), Preview::Url("https://xkcd.com/614/".to_owned()));

    let newest = answer(&XKCD, "3329", "", XKCD_CESIUM);
    assert_eq!(titles(&newest), ["#3329: Cesium Atom"]);
}

#[test]
fn xkcd_has_nothing_for_a_missing_number() {
    let missing = match run(&XKCD, "404", "", 404, b"") {
        Step::Done(answer) => answer,
        other => panic!("an answer is expected, got {other:?}"),
    };
    assert!(missing.results.is_empty());
    assert_eq!(button(&missing), "XKCD '404' Not Found");

    for query in ["0", "99999999999999999999"] {
        let Step::Done(answer) = XKCD.start(&ctx(query, "")) else { panic!("no request is expected") };
        assert!(answer.results.is_empty());
        assert_eq!(button(&answer), format!("XKCD '{query}' Not Found"));
    }
}

#[test]
fn xkcd_searches_titles_newest_first() {
    let Step::Next { request, .. } = XKCD.start(&ctx("matrix", "")) else { panic!("a request is expected") };
    assert_eq!(request.url, "https://xkcd.com/archive/");
    assert_eq!(request.keep_secs, 3_600);

    let found = answer(&XKCD, "matrix", "", XKCD_ARCHIVE);
    assert_eq!(titles(&found), ["#566: Matrix Revisited", "#184: Matrix Transform"]);
    assert_eq!(ids(&found), ["xkcd 566", "xkcd 184"]);
    assert_eq!(button(&found), "XKCD 'matrix' Found 2 results");
    assert_eq!(found.results[0].description.as_deref(), Some("2009-04-08"));
    assert_eq!(found.results[1].description.as_deref(), Some("2006-11-15"));
    assert_eq!(html(&found, 0), "<b><a href=\"https://xkcd.com/566/\">#566: Matrix Revisited</a></b>");
    assert_eq!(*preview(&found, 0), Preview::Url("https://xkcd.com/566/".to_owned()));
    assert_eq!(found.results[0].thumb, None);
    assert_eq!(found.next_offset, None);

    let exact_first = answer(&XKCD, "woodpecker", "", XKCD_ARCHIVE);
    assert_eq!(titles(&exact_first), ["#614: Woodpecker"]);
    let inside = answer(&XKCD, "ATOM", "", XKCD_ARCHIVE);
    assert_eq!(titles(&inside), ["#3329: Cesium Atom"]);
}

#[test]
fn xkcd_reads_titles_with_markup_and_entities() {
    let pizza = answer(&XKCD, "pizza", "", XKCD_ARCHIVE);
    assert_eq!(titles(&pizza), ["#3142: <City>-Style Pizza"]);
    assert_eq!(html(&pizza, 0), "<b><a href=\"https://xkcd.com/3142/\">#3142: &lt;City&gt;-Style Pizza</a></b>");

    let house = answer(&XKCD, "house", "", XKCD_ARCHIVE);
    assert_eq!(titles(&house), ["#472: House of Pancakes"]);
    assert_eq!(house.results[0].description.as_deref(), Some("2008-09-05"));

    let roll = answer(&XKCD, "d&d", "", XKCD_ARCHIVE);
    assert_eq!(titles(&roll), ["#3028: D&D Roll"]);
    assert_eq!(html(&roll, 0), "<b><a href=\"https://xkcd.com/3028/\">#3028: D&amp;D Roll</a></b>");
}

#[test]
fn xkcd_says_not_found_for_unknown_titles() {
    let none = answer(&XKCD, "hello", "", XKCD_ARCHIVE);
    assert!(none.results.is_empty());
    assert_eq!(button(&none), "XKCD 'hello' Not Found");
}

#[test]
fn xkcd_pages_ten_comics_at_a_time() {
    let archive: String =
        (1..=25).rev().map(|n| format!("<a href=\"/{n}/\" title=\"2020-1-{n}\">Comic {n}</a><br/>\n")).collect();
    let first = answer(&XKCD, "comic", "", archive.as_bytes());
    assert_eq!(first.results.len(), 10);
    assert_eq!(first.results[0].id, "xkcd 25");
    assert_eq!(first.next_offset.as_deref(), Some("10"));
    assert_eq!(button(&first), "XKCD 'comic' Found 25 results");

    let second = answer(&XKCD, "comic", "10", archive.as_bytes());
    assert_eq!(second.results[0].id, "xkcd 15");
    assert_eq!(second.next_offset.as_deref(), Some("20"));
    let third = answer(&XKCD, "comic", "20", archive.as_bytes());
    assert_eq!(ids(&third), ["xkcd 5", "xkcd 4", "xkcd 3", "xkcd 2", "xkcd 1"]);
    assert_eq!(third.next_offset, None);
}

#[test]
fn xkcd_reports_pages_it_cannot_read() {
    assert_eq!(failure(&XKCD, "matrix", 200, b"<html>Just a moment...</html>"), Failure::Changed);
    assert_eq!(failure(&XKCD, "matrix", 429, b""), Failure::RateLimited);
    assert_eq!(failure(&XKCD, "matrix", 403, b""), Failure::Blocked);
    assert_eq!(failure(&XKCD, "614", 200, b"not json"), Failure::Changed);
    assert_eq!(failure(&XKCD, "614", 200, b"{}"), Failure::Changed);
    assert_eq!(failure(&XKCD, "614", 200, b"[1, 2]"), Failure::Changed);
    assert_eq!(failure(&XKCD, "614", 500, b""), Failure::Network);
}
