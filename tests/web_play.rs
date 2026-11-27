use betterusebot::core::answer::{Answer, Article, Content, Preview};
use betterusebot::core::providers::play::{BOOKS, MOVIES, STORE};
use betterusebot::core::providers::{Ctx, Failure, Response, Site, Step};

fn ctx(query: &str) -> Ctx<'_> {
    Ctx { query, offset: "", key: None, region: "in" }
}

fn reply(status: u16, body: &str) -> Response {
    Response { status, headers: Vec::new(), body: body.as_bytes().to_vec() }
}

fn run(site: &dyn Site, query: &str, status: u16, body: &str) -> Step {
    site.step(&ctx(query), "", &reply(status, body))
}

fn done(site: &dyn Site, query: &str, body: &str) -> Answer {
    match run(site, query, 200, body) {
        Step::Done(answer) => answer,
        other => panic!("not done: {other:?}"),
    }
}

fn html(article: &Article) -> &str {
    match &article.content {
        Content::Text(post) => &post.html,
        other => panic!("not a text result: {other:?}"),
    }
}

fn blob(data: &str) -> String {
    format!(
        "<script class=\"ds:4\" nonce=\"x\">AF_initDataCallback({{key: 'ds:4', hash: '7', data:{data}, sideChannel: \
         {{}}}});</script>"
    )
}

#[test]
fn each_kind_searches_its_category_in_the_store_region() {
    for (site, kind) in [(&MOVIES, "movies"), (&BOOKS, "books"), (&STORE, "apps")] {
        let Step::Next { request, .. } = site.start(&ctx("hello world")) else { panic!("no request") };
        assert_eq!(request.url, format!("https://play.google.com/store/search?q=hello+world&c={kind}&hl=en&gl=IN"));
        assert!(request.headers.iter().any(|(name, value)| name == "User-Agent" && value.starts_with("Mozilla/5.0")));
        assert!(request.headers.iter().any(|(name, value)| name == "Accept-Language" && value == "en"));
    }
}

#[test]
fn play_store_lists_twenty_apps_with_developer_rating_and_installs() {
    let answer = done(&STORE, "hello", include_str!("fixtures/play/apps_hello.html"));
    assert_eq!(answer.results.len(), 20);
    assert_eq!(answer.button.as_deref(), Some("Found 20 results for 'hello' query"));
    assert_eq!(answer.next_offset, None);
    let first = &answer.results[0];
    let url = "https://play.google.com/store/apps/details?id=sg.bigo.hellotalk";
    assert_eq!(first.id, "GPS 0 sg.bigo.hellotalk");
    assert_eq!(first.title, "Hello Yo - Group Chat Rooms Hello Yo Pte. Ltd.");
    assert_eq!(first.description.as_deref(), Some("3.6★ (50,000,000+) Hello Yo Pte. Ltd."));
    assert_eq!(first.url.as_deref(), Some(url));
    assert_eq!(
        first.thumb.as_deref(),
        Some(
            "https://play-lh.googleusercontent.com/nAbhnKYZGgOOBvKBtk9azBBOWWqD6QM46cugHuumTtlTEMiCFPKDR5cruRnCeXkVMFg5FW\
             nlrDbTbTpmYYMw=s1024"
        )
    );
    assert_eq!(
        html(first),
        "<b><a href=\"https://play.google.com/store/apps/details?id=sg.bigo.hellotalk\">Hello Yo - Group Chat Rooms \
         Hello Yo Pte. Ltd.</a></b> \n<blockquote expandable>3.6★ (50,000,000+) Hello Yo Pte. Ltd.</blockquote>"
    );
    let Content::Text(post) = &first.content else { unreachable!() };
    assert_eq!(post.preview, Preview::Url(url.to_owned()));
    let unrated = &answer.results[1];
    assert_eq!(unrated.id, "GPS 1 dev.gozapp.hellohashtag");
    assert_eq!(unrated.description.as_deref(), Some("(1,000+) Gozapp"));
    assert_eq!(answer.results[2].id, "GPS 2 com.zentech.helloproduct");
}

#[test]
fn play_store_puts_the_exact_match_card_first() {
    let answer = done(&STORE, "whatsapp", include_str!("fixtures/play/apps_whatsapp.html"));
    assert_eq!(answer.results.len(), 20);
    let top = &answer.results[0];
    assert_eq!(top.id, "GPS 0 com.whatsapp");
    assert_eq!(top.title, "WhatsApp WhatsApp LLC");
    assert_eq!(top.description.as_deref(), Some("4.4★ (10,000,000,000+) WhatsApp LLC"));
    assert_eq!(top.url.as_deref(), Some("https://play.google.com/store/apps/details?id=com.whatsapp"));
    assert!(top.thumb.as_deref().is_some_and(|thumb| thumb.ends_with("=s1024")));
    assert_eq!(answer.results[1].id, "GPS 1 com.whatsapp.w4b");
    assert_eq!(answer.results[1].title, "WhatsApp Business WhatsApp LLC");
}

#[test]
fn play_store_without_matches_answers_nothing() {
    let answer = done(&STORE, "qzxqzxvbnmplk", include_str!("fixtures/play/apps_none.html"));
    assert!(answer.results.is_empty());
    assert_eq!(answer.button.as_deref(), Some("Found 0 results for 'qzxqzxvbnmplk' query"));
}

#[test]
fn play_movies_lists_titles_with_star_ratings() {
    let answer = done(&MOVIES, "inception", include_str!("fixtures/play/movies_inception.html"));
    let ids: Vec<&str> = answer.results.iter().map(|result| result.id.as_str()).collect();
    let expected = ["VDVz53M2kJs.P", "a9Zk7FAFvVg.P", "gsK5t2alFWQ.P", "H6DUujPzr4Q.P", "EaayI0ZlLok.P"];
    let expected: Vec<String> = expected.iter().enumerate().map(|(index, id)| format!("GPM {index} {id}")).collect();
    assert_eq!(ids, expected);
    assert_eq!(answer.button.as_deref(), Some("Found 5 results for 'inception' query"));
    let first = &answer.results[0];
    assert_eq!(first.title, "Inception");
    assert_eq!(first.description.as_deref(), Some("4.8★ (Rated 4.8 stars out of five stars)"));
    assert_eq!(first.url.as_deref(), Some("https://play.google.com/store/movies/details/Inception?id=VDVz53M2kJs.P"));
    assert!(first.thumb.as_deref().is_some_and(|thumb| thumb.ends_with("AUKI9nw8=s1024")));
    assert_eq!(
        html(first),
        "<b><a href=\"https://play.google.com/store/movies/details/Inception?id=VDVz53M2kJs.P\">Inception</a></b> \n\
         <blockquote expandable>4.8★ (Rated 4.8 stars out of five stars)</blockquote>"
    );
    assert_eq!(answer.results[2].title, "Godzilla (2014)");
    assert_eq!(
        answer.results[4].url.as_deref(),
        Some("https://play.google.com/store/movies/details/The_Dark_Knight_Rises?id=EaayI0ZlLok.P")
    );
}

#[test]
fn play_books_lists_ebooks_then_audiobooks_with_prices() {
    let answer = done(&BOOKS, "hello", include_str!("fixtures/play/books_hello.html"));
    assert_eq!(answer.results.len(), 40);
    assert_eq!(answer.button.as_deref(), Some("Found 40 results for 'hello' query"));
    let first = &answer.results[0];
    assert_eq!(first.id, "GPB 0 72FCDwAAQBAJ");
    assert_eq!(first.title, "Hello World: The essential book for understanding…");
    assert_eq!(
        first.description.as_deref(),
        Some("4.5★ (Rated 4.5 stars out of five stars) Was ₹441.61, now reduced to ₹309.13")
    );
    assert_eq!(
        first.url.as_deref(),
        Some("https://play.google.com/store/books/details/Hannah_Fry_Hello_World?id=72FCDwAAQBAJ")
    );
    assert_eq!(
        first.thumb.as_deref(),
        Some("https://play.google.com/books/publisher/content/images/frontcover/72FCDwAAQBAJ?fife=w512-h512")
    );
    assert!(html(first).contains(
        ">Hello World: The essential book for understanding AI - from the prizewinning mathematician and The Rest is \
         Science host</a></b> \n"
    ));
    assert_eq!(answer.results[2].description.as_deref(), Some("4.4★ (Rated 4.4 stars out of five stars) Free"));
    let audiobook = &answer.results[20];
    assert_eq!(audiobook.id, "GPB 20 AQAAAECSvT79vM");
    assert_eq!(
        audiobook.url.as_deref(),
        Some("https://play.google.com/store/audiobooks/details/DK_Travel_Hello_South_Korea?id=AQAAAECSvT79vM")
    );
    let last = &answer.results[39];
    assert_eq!(last.id, "GPB 39 AQAAAIBa-CN4aM");
    assert_eq!(last.description.as_deref(), Some("Was ₹2,726.50, now reduced to ₹1,772.22"));
    assert!(last.thumb.as_deref().is_some_and(|thumb| thumb.ends_with("jjYN8=s1024")));
}

#[test]
fn play_books_without_matches_answers_nothing() {
    let answer = done(&BOOKS, "qzxqzxvbnmplk", include_str!("fixtures/play/books_none.html"));
    assert!(answer.results.is_empty());
    assert_eq!(answer.button.as_deref(), Some("Found 0 results for 'qzxqzxvbnmplk' query"));
}

#[test]
fn pages_of_another_shape_mean_the_site_changed() {
    let changed = Step::Fail(Failure::Changed);
    assert_eq!(run(&STORE, "hello", 200, "<html><body>Google Play</body></html>"), changed);
    assert_eq!(run(&STORE, "hello", 200, &blob("{\"a\":1}")), changed);
    assert_eq!(run(&MOVIES, "hello", 200, &blob("[[null,[[null,null,null,[\"token\"]]]]]")), changed);
    let broken = format!("[[null,[[{}[[[1,2],[3]]]]]]]", "null,".repeat(21));
    assert_eq!(run(&BOOKS, "hello", 200, &blob(&broken)), changed);
    assert_eq!(run(&BOOKS, "hello", 404, ""), changed);
}

#[test]
fn refusals_and_throttling_are_reported() {
    assert_eq!(run(&STORE, "hello", 429, ""), Step::Fail(Failure::RateLimited));
    assert_eq!(run(&MOVIES, "hello", 403, ""), Step::Fail(Failure::Blocked));
    let captcha = "<html><body>Our systems have detected unusual traffic from your computer network.</body></html>";
    assert_eq!(run(&BOOKS, "hello", 200, captcha), Step::Fail(Failure::Blocked));
    assert_eq!(run(&BOOKS, "hello", 503, ""), Step::Fail(Failure::Network));
}
