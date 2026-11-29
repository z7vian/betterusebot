use betterusebot::core::answer::{Answer, Content, Preview};
use betterusebot::core::providers::{
    Ctx, Failure, Method, Request, Response, Site, Step, bookmyshow, dailymotion, netflix, sonyliv, vimeo,
};

fn ctx<'a>(query: &'a str, offset: &'a str, key: Option<&'a str>, region: &'a str) -> Ctx<'a> {
    Ctx { query, offset, key, region }
}

fn reply(status: u16, body: &str) -> Response {
    Response { status, headers: Vec::new(), body: body.as_bytes().to_vec() }
}

fn first(site: &dyn Site, ctx: &Ctx<'_>) -> (Request, String) {
    match site.start(ctx) {
        Step::Next { request, carry } => (request, carry),
        other => panic!("expected a request, got {other:?}"),
    }
}

fn run(site: &dyn Site, ctx: &Ctx<'_>, status: u16, body: &str) -> Step {
    let (_, carry) = first(site, ctx);
    site.step(ctx, &carry, &reply(status, body))
}

fn done(step: Step) -> Answer {
    match step {
        Step::Done(answer) => answer,
        other => panic!("expected an answer, got {other:?}"),
    }
}

fn post(answer: &Answer, index: usize) -> (&str, &Preview) {
    match &answer.results[index].content {
        Content::Text(post) => (post.html.as_str(), &post.preview),
        other => panic!("expected text, got {other:?}"),
    }
}

fn header<'a>(request: &'a Request, name: &str) -> Option<&'a str> {
    request.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
}

fn unique(answer: &Answer) {
    let mut ids: Vec<&str> = answer.results.iter().map(|a| a.id.as_str()).collect();
    assert!(ids.iter().all(|id| id.len() <= 64));
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), answer.results.len());
}

const NETFLIX: &str = include_str!("fixtures/netflix/inception.json");
const VIMEO: &str = include_str!("fixtures/vimeo/inception.json");
const VIMEO_DENIED: &str = include_str!("fixtures/vimeo/unauthorized.json");
const VIMEO_VIEWER: &str = include_str!("fixtures/vimeo/viewer.json");
const DAILYMOTION: &str = include_str!("fixtures/dailymotion/inception.json");
const DAILYMOTION_EMPTY: &str = include_str!("fixtures/dailymotion/empty.json");
const DAILYMOTION_ERROR: &str = include_str!("fixtures/dailymotion/error.json");
const BOOKMYSHOW: &str = include_str!("fixtures/bookmyshow/avatar.json");
const SONYLIV: &str = include_str!("fixtures/sonyliv/scam.json");
const SONYLIV_EMPTY: &str = include_str!("fixtures/sonyliv/geo-empty.json");

#[test]
fn netflix_request_searches_wikidata_with_a_contact_agent() {
    let (request, carry) = first(&netflix::NETFLIX, &ctx("say \"hi\"", "20", None, "in"));
    assert_eq!(carry, "20");
    assert_eq!(request.method, Method::Get);
    assert!(request.url.starts_with("https://query.wikidata.org/sparql?format=json&query="));
    assert!(request.url.contains("say%20%5C%22hi%5C%22%20haswbstatement%3AP1874"));
    assert!(request.url.contains("sroffset%20%2220%22"));
    assert!(header(&request, "User-Agent").is_some_and(|ua| ua.starts_with("betterusebot/")));
    assert_eq!(header(&request, "Accept"), Some("application/sparql-results+json"));
}

#[test]
fn netflix_parses_a_title_with_a_preview_and_no_buttons() {
    let answer = done(run(&netflix::NETFLIX, &ctx("inception", "", None, "in"), 200, NETFLIX));
    assert_eq!(answer.results.len(), 1);
    let article = &answer.results[0];
    assert_eq!(article.id, "NF 70131314");
    assert_eq!(article.title, "Inception 2010");
    assert_eq!(article.description.as_deref(), Some("2010 film directed by Christopher Nolan & <more>"));
    assert!(article.rows.is_empty());
    let (html, preview) = post(&answer, 0);
    assert!(html.starts_with(
        "<b><a href=\"https://www.netflix.com/title/70131314\">Inception 2010</a></b>\n<blockquote expandable>"
    ));
    assert!(html.contains("Nolan &amp; &lt;more&gt;"));
    assert!(html.contains("https://www.imdb.com/title/tt1375666/"));
    assert_eq!(preview, &Preview::Url("https://www.netflix.com/title/70131314".to_owned()));
    assert_eq!(answer.button.as_deref(), Some("Found 1 results for 'inception' query"));
    assert_eq!(answer.next_offset, None);
    unique(&answer);
}

#[test]
fn netflix_full_page_offers_the_next_one() {
    let row = r#"{"itemLabel":{"value":"T"},"netflix":{"value":"N"}}"#;
    let rows: Vec<String> = (0..10).map(|i| row.replace('N', &format!("{}", 100 + i))).collect();
    let body = format!(r#"{{"results":{{"bindings":[{}]}}}}"#, rows.join(","));
    let answer = done(run(&netflix::NETFLIX, &ctx("t", "10", None, "in"), 200, &body));
    assert_eq!(answer.results.len(), 10);
    assert_eq!(answer.next_offset.as_deref(), Some("20"));
    unique(&answer);
}

#[test]
fn netflix_skips_items_without_a_numeric_netflix_id_and_handles_no_hits() {
    let body = r#"{"results":{"bindings":[{"itemLabel":{"value":"A"},"netflix":{"value":"x/../1"}}]}}"#;
    let answer = done(run(&netflix::NETFLIX, &ctx("a", "", None, "in"), 200, body));
    assert!(answer.results.is_empty());
    assert_eq!(answer.button.as_deref(), Some("No results for 'a'"));
}

#[test]
fn netflix_failures() {
    let site = &netflix::NETFLIX;
    let c = ctx("q", "", None, "in");
    assert_eq!(run(site, &c, 200, "[]"), Step::Fail(Failure::Changed));
    assert_eq!(run(site, &c, 200, "<html>"), Step::Fail(Failure::Changed));
    assert_eq!(run(site, &c, 429, ""), Step::Fail(Failure::RateLimited));
    assert_eq!(run(site, &c, 403, ""), Step::Fail(Failure::Blocked));
    assert_eq!(run(site, &c, 503, ""), Step::Fail(Failure::Network));
}

#[test]
fn vimeo_needs_its_token() {
    assert_eq!(vimeo::VIMEO.key(), Some("VIMEO_TOKEN"));
    assert_eq!(vimeo::VIMEO.start(&ctx("inception", "", None, "in")), Step::Fail(Failure::NoKey));
}

#[test]
fn vimeo_request_sends_the_token_and_page() {
    let (request, carry) = first(&vimeo::VIMEO, &ctx("a b", "3", Some("tok"), "in"));
    assert_eq!(carry, "3");
    assert!(request.url.starts_with("https://api.vimeo.com/videos?query=a%20b&page=3&per_page=10&fields="));
    assert_eq!(header(&request, "Authorization"), Some("bearer tok"));
}

#[test]
fn vimeo_parses_videos_and_the_next_page() {
    let answer = done(run(&vimeo::VIMEO, &ctx("inception", "", Some("tok"), "in"), 200, VIMEO));
    assert_eq!(answer.results.len(), 3);
    let first = &answer.results[0];
    assert_eq!(first.id, "VM 43528070");
    assert_eq!(first.title, "LEGO 'Inception'");
    assert_eq!(first.description.as_deref(), Some("Duration: 2:23 | Visual Effects & Concept Design"));
    assert!(first.thumb.as_deref().is_some_and(|t| t.starts_with("https://i.vimeocdn.com/video/302217912")));
    let (html, preview) = post(&answer, 0);
    assert!(
        html.starts_with("<b><a href=\"https://vimeo.com/43528070\">LEGO 'Inception'</a></b>\n<blockquote expandable>")
    );
    assert!(html.contains("By Visual Effects &amp; Concept Design"));
    assert_eq!(preview, &Preview::Url("https://vimeo.com/43528070".to_owned()));
    assert_eq!(answer.button.as_deref(), Some("Found 3 / 13881 results for 'inception' query"));
    assert_eq!(answer.next_offset.as_deref(), Some("2"));
    unique(&answer);
}

#[test]
fn vimeo_last_page_has_no_next_offset() {
    let body = r#"{"total":1,"page":1,"paging":{"next":null},"data":[{"uri":"/videos/1","name":"N","link":"https://vimeo.com/1","duration":3725}]}"#;
    let answer = done(run(&vimeo::VIMEO, &ctx("n", "", Some("tok"), "in"), 200, body));
    assert_eq!(answer.next_offset, None);
    assert_eq!(answer.results[0].description.as_deref(), Some("Duration: 1:02:05"));
    assert_eq!(answer.results[0].thumb, None);
}

#[test]
fn vimeo_failures() {
    let site = &vimeo::VIMEO;
    let c = ctx("q", "", Some("tok"), "in");
    assert_eq!(run(site, &c, 401, VIMEO_DENIED), Step::Fail(Failure::Blocked));
    assert_eq!(run(site, &c, 429, ""), Step::Fail(Failure::RateLimited));
    assert_eq!(run(site, &c, 503, ""), Step::Fail(Failure::Network));
    assert_eq!(run(site, &c, 200, VIMEO_DENIED), Step::Fail(Failure::Changed));
    assert_eq!(run(site, &c, 200, "[]"), Step::Fail(Failure::Changed));
}

#[test]
fn vimeo_without_a_token_falls_back_to_the_web_token() {
    let web = vimeo::VIMEO.fallback().expect("keyless fallback");
    assert_eq!(web.key(), None);
    let (request, carry) = first(web, &ctx("a b", "3", None, "in"));
    assert_eq!(request.url, "https://vimeo.com/_next/viewer");
    assert!(request.keep_secs > 0 && request.keep_secs < 900);
    assert_ne!(carry, "3");
}

#[test]
fn vimeo_web_token_leads_to_the_search() {
    let web = &vimeo::VIMEO_WEB;
    let c = ctx("a b", "3", None, "in");
    let (_, carry) = first(web, &c);
    let Step::Next { request, carry } = web.step(&c, &carry, &reply(200, VIMEO_VIEWER)) else {
        panic!("expected the search request");
    };
    assert_eq!(carry, "3");
    assert!(request.url.starts_with("https://api.vimeo.com/videos?query=a%20b&page=3&per_page=10&fields="));
    assert_eq!(header(&request, "Authorization"), Some("jwt eyJ0ZXN0"));
    assert_eq!(request.keep_secs, 0);
}

#[test]
fn vimeo_web_parses_the_search_like_the_keyed_path() {
    let c = ctx("inception", "", None, "in");
    let (_, carry) = first(&vimeo::VIMEO_WEB, &c);
    let Step::Next { carry, .. } = vimeo::VIMEO_WEB.step(&c, &carry, &reply(200, VIMEO_VIEWER)) else {
        panic!("expected the search request");
    };
    let answer = done(vimeo::VIMEO_WEB.step(&c, &carry, &reply(200, VIMEO)));
    let keyed = done(run(&vimeo::VIMEO, &ctx("inception", "", Some("tok"), "in"), 200, VIMEO));
    assert_eq!(answer, keyed);
    assert_eq!(answer.results.len(), 3);
    assert_eq!(answer.next_offset.as_deref(), Some("2"));
}

#[test]
fn vimeo_web_failures() {
    let web = &vimeo::VIMEO_WEB;
    let c = ctx("q", "", None, "in");
    assert_eq!(run(web, &c, 200, r#"{"user":null}"#), Step::Fail(Failure::Changed));
    assert_eq!(run(web, &c, 200, "<html></html>"), Step::Fail(Failure::Changed));
    assert_eq!(run(web, &c, 403, ""), Step::Fail(Failure::Blocked));
    assert_eq!(run(web, &c, 429, ""), Step::Fail(Failure::RateLimited));
    assert_eq!(web.step(&c, "1", &reply(401, VIMEO_DENIED)), Step::Fail(Failure::Blocked));
}

#[test]
fn dailymotion_request_carries_the_query() {
    let (request, carry) = first(&dailymotion::DAILYMOTION, &ctx("cats & dogs", "", None, "in"));
    assert_eq!(carry, "1");
    assert_eq!(
        request.url,
        "https://api.dailymotion.com/videos?fields=duration,id,thumbnail_240_url,title,url&limit=10&page=1&search=cats%20%26%20dogs"
    );
    let (request, _) = first(&dailymotion::DAILYMOTION, &ctx("cats", "4", None, "in"));
    assert!(request.url.contains("&page=4&"));
    let (request, _) = first(&dailymotion::DAILYMOTION, &ctx("cats", "400", None, "in"));
    assert!(request.url.contains("&page=1&"));
}

#[test]
fn dailymotion_parses_videos_with_real_counts() {
    let answer = done(run(&dailymotion::DAILYMOTION, &ctx("inception", "", None, "in"), 200, DAILYMOTION));
    assert_eq!(answer.results.len(), 3);
    assert_eq!(answer.results[0].id, "DM x7z41lv");
    assert_eq!(answer.results[0].description.as_deref(), Some("Duration: 1:45"));
    assert_eq!(answer.results[0].thumb.as_deref(), Some("https://s2.dmcdn.net/v/Slc0Z1gwbRf-Ep3fC/x240"));
    assert_eq!(answer.results[2].description.as_deref(), Some("Duration: 1:07:42"));
    let (html, preview) = post(&answer, 1);
    assert_eq!(
        html,
        "<b><a href=\"https://www.dailymotion.com/video/xl0y6m\">Inception - DVD Bonus - The Inception of Inception</a></b>\nDuration: 1:37"
    );
    assert_eq!(preview, &Preview::Url("https://www.dailymotion.com/video/xl0y6m".to_owned()));
    let button = answer.button.as_deref().unwrap_or_default();
    assert_eq!(button, "Found 3 / 1000 results for 'inception' query");
    assert!(!button.contains("undefined"));
    assert_eq!(answer.next_offset.as_deref(), Some("2"));
    unique(&answer);
}

#[test]
fn dailymotion_stops_paging_at_the_last_page() {
    let c = ctx("inception", "100", None, "in");
    let answer = done(run(&dailymotion::DAILYMOTION, &c, 200, DAILYMOTION));
    assert_eq!(answer.next_offset, None);
    let answer = done(run(&dailymotion::DAILYMOTION, &ctx("zzz", "", None, "in"), 200, DAILYMOTION_EMPTY));
    assert!(answer.results.is_empty());
    assert_eq!(answer.next_offset, None);
    assert_eq!(answer.button.as_deref(), Some("No results for 'zzz'"));
}

#[test]
fn dailymotion_failures() {
    let site = &dailymotion::DAILYMOTION;
    let c = ctx("q", "", None, "in");
    assert_eq!(run(site, &c, 400, DAILYMOTION_ERROR), Step::Fail(Failure::Changed));
    assert_eq!(run(site, &c, 200, DAILYMOTION_ERROR), Step::Fail(Failure::Changed));
    assert_eq!(run(site, &c, 429, ""), Step::Fail(Failure::RateLimited));
    assert_eq!(run(site, &c, 403, ""), Step::Fail(Failure::Blocked));
}

#[test]
fn bookmyshow_short_queries_send_nothing() {
    let answer = done(bookmyshow::BOOKMYSHOW.start(&ctx("ab", "", None, "in")));
    assert!(answer.results.is_empty());
    assert_eq!(answer.button.as_deref(), Some("Type at least 3 characters"));
}

#[test]
fn bookmyshow_request() {
    let (request, _) = first(&bookmyshow::BOOKMYSHOW, &ctx("avatar 2", "", None, "in"));
    assert_eq!(request.url, "https://in.bookmyshow.com/api/v1/search/dynamic?q=avatar%202");
    assert_eq!(header(&request, "Accept"), Some("application/json"));
    assert!(header(&request, "User-Agent").is_some());
}

#[test]
fn bookmyshow_parses_cards() {
    let answer = done(run(&bookmyshow::BOOKMYSHOW, &ctx("avatar", "", None, "in"), 200, BOOKMYSHOW));
    assert_eq!(answer.results.len(), 3);
    let first = &answer.results[0];
    assert_eq!(first.id, "BM ET00407893");
    assert_eq!(first.title, "Avatar: Fire and Ash");
    assert_eq!(first.description.as_deref(), Some("In movies | Out of Cinemas | English, Kannada & 4 more"));
    assert!(first.thumb.as_deref().is_some_and(|t| t.contains("et00407893")));
    let (html, preview) = post(&answer, 0);
    assert_eq!(
        html,
        "<b><a href=\"https://in.bookmyshow.com/movies/avatar-fire-and-ash/ET00407893\">Avatar: Fire and Ash</a></b>\n<blockquote expandable>In movies | Out of Cinemas\nEnglish, Kannada &amp; 4 more</blockquote>"
    );
    assert_eq!(preview, &Preview::Url("https://in.bookmyshow.com/movies/avatar-fire-and-ash/ET00407893".to_owned()));
    assert_eq!(answer.results[2].description.as_deref(), Some("In upcoming movies | Hindi"));
    assert_eq!(answer.button.as_deref(), Some("Found 3 results for 'avatar' query"));
    assert_eq!(answer.next_offset, None);
    unique(&answer);
}

#[test]
fn bookmyshow_no_hits_and_failures() {
    let site = &bookmyshow::BOOKMYSHOW;
    let c = ctx("zzzz", "", None, "in");
    let answer = done(run(site, &c, 200, r#"{"metadata":{"totalHits":0}}"#));
    assert!(answer.results.is_empty());
    assert_eq!(answer.button.as_deref(), Some("No results for 'zzzz'"));
    assert_eq!(
        run(site, &c, 200, r#"{"metadata":{"totalHits":5},"data":{"widgets":{}}}"#),
        Step::Fail(Failure::Changed)
    );
    assert_eq!(run(site, &c, 200, "{}"), Step::Fail(Failure::Changed));
    assert_eq!(run(site, &c, 200, "[]"), Step::Fail(Failure::Changed));
    assert_eq!(run(site, &c, 403, "blocked"), Step::Fail(Failure::Blocked));
    assert_eq!(run(site, &c, 429, ""), Step::Fail(Failure::RateLimited));
}

#[test]
fn sonyliv_request_uses_the_region_country() {
    let (request, carry) = first(&sonyliv::SONYLIV, &ctx("scam 1992", "", None, "bd"));
    assert_eq!(carry, "0");
    assert_eq!(
        request.url,
        "https://apiv2.sonyliv.com/AGL/4.8/A/ENG/WEB/BD/ALL/TRAY/SEARCH?query=scam%201992&from=0&to=9&app_version=3.6.88&kids_safe=false&filter_tabs=All"
    );
    let (request, carry) = first(&sonyliv::SONYLIV, &ctx("scam", "10", None, "in"));
    assert_eq!(carry, "10");
    assert!(request.url.contains("/WEB/IN/ALL/TRAY/SEARCH?query=scam&from=10&to=19&"));
    let (request, _) = first(&sonyliv::SONYLIV, &ctx("scam", "", None, "../"));
    assert!(request.url.contains("/WEB/IN/"));
}

#[test]
fn sonyliv_parses_assets() {
    let answer = done(run(&sonyliv::SONYLIV, &ctx("scam", "", None, "us"), 200, SONYLIV));
    assert_eq!(answer.results.len(), 2);
    let first = &answer.results[0];
    assert_eq!(first.id, "SL 1700000292");
    assert_eq!(first.title, "Scam 1992 The Harshad Mehta Story");
    assert_eq!(first.description.as_deref(), Some("2020 | Based on True Events, Biopic, Thriller | 18+"));
    assert!(first.thumb.as_deref().is_some_and(|t| t.ends_with("scam1992_29april_portrait_thumb.jpg")));
    let (html, preview) = post(&answer, 0);
    assert!(html.starts_with(
        "<b><a href=\"https://www.sonyliv.com/shows/scam-1992-the-harshad-mehta-story-1700000292\">Scam 1992 The Harshad Mehta Story</a></b>\n<blockquote expandable>'Scam' is about"
    ));
    assert_eq!(
        preview,
        &Preview::Url("https://www.sonyliv.com/shows/scam-1992-the-harshad-mehta-story-1700000292".to_owned())
    );
    assert_eq!(answer.results[1].url.as_deref(), Some("https://www.sonyliv.com/movies/scam-2010-1790007928"));
    assert!(answer.results[1].thumb.as_deref().is_some_and(|t| t.contains("landscapeThumb")));
    assert_eq!(answer.button.as_deref(), Some("Found 2 / 28 results for 'scam' query"));
    assert_eq!(answer.next_offset.as_deref(), Some("10"));
    unique(&answer);
}

#[test]
fn sonyliv_stops_paging_and_handles_geo_empty() {
    let answer = done(run(&sonyliv::SONYLIV, &ctx("scam", "20", None, "us"), 200, SONYLIV));
    assert_eq!(answer.next_offset, None);
    let answer = done(run(&sonyliv::SONYLIV, &ctx("scam", "", None, "in"), 200, SONYLIV_EMPTY));
    assert!(answer.results.is_empty());
    assert_eq!(answer.button.as_deref(), Some("No results for 'scam'"));
}

#[test]
fn sonyliv_failures() {
    let site = &sonyliv::SONYLIV;
    let c = ctx("q", "", None, "us");
    assert_eq!(run(site, &c, 200, "{}"), Step::Fail(Failure::Changed));
    assert_eq!(run(site, &c, 200, "[]"), Step::Fail(Failure::Changed));
    assert_eq!(run(site, &c, 403, "Access Denied"), Step::Fail(Failure::Blocked));
    assert_eq!(run(site, &c, 429, ""), Step::Fail(Failure::RateLimited));
}
