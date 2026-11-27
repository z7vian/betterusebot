use betterusebot::core::answer::{Answer, Content, Preview};
use betterusebot::core::providers::{self, Ctx, Failure, Request, Response, Site, Step, coub};

const PAGE_ONE: &str = include_str!("fixtures/coub/search_page1.json");
const PAGE_TWO: &str = include_str!("fixtures/coub/search_page2.json");

const MP4: &str = "https://attachments-cdn-s.coub.com/coub_storage/coub/simple/cw_video_for_sharing/e2b42f4795e/\
                   bb3d9489581172a43790d/1647563351_looped_1647563351.mp4";
const THUMB: &str = "https://attachments-cdn-s.coub.com/coub_storage/coub/simple/cw_image/06aa6558e09/\
                     dfb384df4e05fb9d10396/1528550974_00032.jpg";

fn ctx<'a>(query: &'a str, offset: &'a str) -> Ctx<'a> {
    Ctx { query, offset, key: None, region: "in" }
}

fn reply(status: u16, body: &str) -> Response {
    Response { status, headers: Vec::new(), body: body.as_bytes().to_vec() }
}

fn run(site: &dyn Site, query: &str, offset: &str, body: &str) -> Answer {
    match site.step(&ctx(query, offset), "", &reply(200, body)) {
        Step::Done(answer) => answer,
        other => panic!("answer expected, got {other:?}"),
    }
}

fn failure(site: &dyn Site, response: &Response) -> Failure {
    match site.step(&ctx("hello", ""), "", response) {
        Step::Fail(failure) => failure,
        other => panic!("failure expected, got {other:?}"),
    }
}

fn ids(answer: &Answer) -> Vec<&str> {
    answer.results.iter().map(|a| a.id.as_str()).collect()
}

fn html(answer: &Answer, index: usize) -> &str {
    let Content::Text(post) = &answer.results[index].content else { panic!("text result expected") };
    &post.html
}

fn first_request(site: &dyn Site, query: &str, offset: &str) -> Request {
    match site.start(&ctx(query, offset)) {
        Step::Next { request, .. } => request,
        other => panic!("request expected, got {other:?}"),
    }
}

fn item(id: u64, extra: &str) -> String {
    format!(
        "{{\"id\":{id},\"title\":\"t{id}\",\"file_versions\":{{\"share\":{{\"default\":\"https://x/{id}.mp4\"}}}},\
         \"image_versions\":{{\"template\":\"https://x/{id}.jpg\"}}{extra}}}"
    )
}

fn page_of(total: u32, items: &[String]) -> String {
    format!("{{\"page\":1,\"per_page\":10,\"total_pages\":{total},\"coubs\":[{}]}}", items.join(","))
}

#[test]
fn the_search_request_asks_for_json_and_the_page_in_the_offset() {
    let first = first_request(&coub::V2, "hello cats", "");
    assert_eq!(first.url, "https://coub.com/api/v2/search/coubs?q=hello%20cats&per_page=10&page=1");
    assert_eq!(first.headers, [("Accept".to_owned(), "application/json".to_owned())]);
    let third = first_request(&coub::COUB, "hello", "3");
    assert_eq!(third.url, "https://coub.com/api/v2/search/coubs?q=hello&per_page=10&page=3");
    let tracks = first_request(&coub::TRACKS, "a&b", "garbage");
    assert_eq!(tracks.url, "https://coub.com/api/v2/search/coubs?q=a%26b&per_page=25&page=1");
    let artists = first_request(&coub::ARTISTS, "hello", "0");
    assert_eq!(artists.url, "https://coub.com/api/v2/search/coubs?q=hello&per_page=25&page=1");
}

#[test]
fn coubs_are_videos_with_the_shareable_mp4_and_a_thumbnail() {
    let answer = run(&coub::V2, "hello", "", PAGE_ONE);
    assert_eq!(answer.results.len(), 9);
    let first = &answer.results[0];
    assert_eq!(first.id, "coub 1 1 0 76714282");
    assert_eq!(first.title, "Hello... (x8)");
    assert_eq!(first.description, None);
    assert_eq!(first.thumb.as_deref(), Some(THUMB));
    assert_eq!(first.content, Content::Video { url: MP4.to_owned(), caption: None });
    assert_eq!(answer.results[1].title, "Hello, Anchorman #Adele_Hello");
    assert_eq!(answer.button.as_deref(), Some("Displaying 9 results for 'hello'"));
    assert_eq!(answer.next_offset.as_deref(), Some("2"));
}

#[test]
fn coub_and_coub_v2_differ_only_in_the_id_prefix() {
    let v2 = run(&coub::V2, "hello", "", PAGE_ONE);
    let plain = run(&coub::COUB, "hello", "", PAGE_ONE);
    assert_eq!(plain.results[0].id, "coub 0 1 0 76714282");
    let strip = |answer: &Answer| -> Vec<_> {
        answer.results.iter().map(|a| (a.title.clone(), a.thumb.clone(), a.content.clone())).collect()
    };
    assert_eq!(strip(&v2), strip(&plain));
    assert_eq!(v2.button, plain.button);
    assert_eq!(v2.next_offset, plain.next_offset);
}

#[test]
fn later_pages_carry_their_page_number_and_keep_paging() {
    let answer = run(&coub::V2, "hello", "2", PAGE_TWO);
    assert_eq!(ids(&answer), ["coub 1 2 0 86757511", "coub 1 2 1 15850784", "coub 1 2 2 12292551"]);
    assert_eq!(answer.next_offset.as_deref(), Some("3"));
    let last = run(&coub::V2, "hello", "3", PAGE_TWO);
    assert_eq!(last.next_offset, None);
}

#[test]
fn restricted_coubs_and_coubs_without_a_video_or_thumbnail_are_skipped() {
    let body = page_of(
        1,
        &[
            item(1, ""),
            item(2, ",\"not_safe_for_work\":true"),
            item(3, ",\"age_restricted\":true"),
            item(4, ",\"not_safe_for_work\":false,\"age_restricted\":null"),
            "{\"id\":5,\"title\":\"no files\",\"file_versions\":{\"share\":{\"default\":null}},\
             \"image_versions\":{\"template\":\"https://x/5.jpg\"}}"
                .to_owned(),
            "{\"id\":6,\"title\":\"no share\",\"file_versions\":null,\
             \"image_versions\":{\"template\":\"https://x/6.jpg\"}}"
                .to_owned(),
            "{\"id\":7,\"title\":\"no thumb\",\"file_versions\":{\"share\":{\"default\":\"https://x/7.mp4\"}},\
             \"image_versions\":null}"
                .to_owned(),
            "{\"id\":8,\"title\":null,\"file_versions\":{\"share\":{\"default\":\"https://x/8.mp4\"}},\
             \"image_versions\":{\"template\":\"https://x/8.jpg\"}}"
                .to_owned(),
        ],
    );
    let answer = run(&coub::V2, "q", "", &body);
    assert_eq!(ids(&answer), ["coub 1 1 0 1", "coub 1 1 1 4", "coub 1 1 2 8"]);
    assert_eq!(answer.results[2].title, "Coub");
    assert_eq!(answer.next_offset, None);
}

#[test]
fn an_empty_page_says_so_and_a_long_query_is_cut_in_the_button() {
    let empty = run(&coub::V2, "zzzz", "", &page_of(0, &[]));
    assert!(empty.results.is_empty());
    assert_eq!(empty.button.as_deref(), Some("No results for 'zzzz'"));
    assert_eq!(empty.next_offset, None);
    let long = run(&coub::V2, "a very long search text that does not fit", "", PAGE_ONE);
    assert_eq!(long.button.as_deref(), Some("Displaying 9 results for 'a very long search text…'"));
}

#[test]
fn tracks_are_the_distinct_songs_of_the_matching_coubs() {
    let answer = run(&coub::TRACKS, "hello", "", PAGE_ONE);
    assert_eq!(
        ids(&answer),
        [
            "coub tracks 1 0 boostee/hello-aloha",
            "coub tracks 1 1 adele/hello",
            "coub tracks 1 2 wild-ire/ragtime-gal",
            "coub tracks 1 3 duck-sauce/barbra-streisand",
            "coub tracks 1 4 martin-solveig/hello-feat-dragonette",
            "coub tracks 1 5",
            "coub tracks 1 6 leo/hello-metal-cover",
        ]
    );
    let adele = &answer.results[1];
    assert_eq!(adele.title, "Hello Adele");
    assert_eq!(adele.description.as_deref(), Some("Hello, Anchorman #Adele_Hello"));
    assert_eq!(adele.url.as_deref(), Some("https://coub.com/music/adele/hello"));
    assert_eq!(adele.thumb, None);
    assert_eq!(
        html(&answer, 1),
        "<b><a href=\"https://coub.com/music/adele/hello\">Hello Adele</a></b> \n\
         <blockquote expandable>Hello, Anchorman #Adele_Hello</blockquote>"
    );
    let Content::Text(post) = &adele.content else { unreachable!() };
    assert_eq!(post.preview, Preview::Auto);
    assert!(adele.rows.is_empty());
    assert_eq!(answer.results[5].title, "Frolic (Curb Your Enthusiasm Theme) Luciano Michelini");
    assert_eq!(answer.button.as_deref(), Some("Displaying 7 results for 'hello'"));
    assert_eq!(answer.next_offset.as_deref(), Some("2"));
}

#[test]
fn artists_are_the_distinct_artists_of_the_matching_coubs() {
    let answer = run(&coub::ARTISTS, "hello", "", PAGE_ONE);
    assert_eq!(
        ids(&answer),
        [
            "coub artists 1 0 boostee",
            "coub artists 1 1 adele",
            "coub artists 1 2 wild-ire",
            "coub artists 1 3 duck-sauce",
            "coub artists 1 4 martin-solveig",
            "coub artists 1 5 luciano-michelini",
            "coub artists 1 6 leo",
        ]
    );
    let wild = &answer.results[2];
    assert_eq!(wild.title, "Wild Ire");
    assert_eq!(wild.description.as_deref(), Some("Ragtime Gal"));
    assert_eq!(wild.url.as_deref(), Some("https://coub.com/music/wild-ire"));
    assert_eq!(html(&answer, 2), "<b><a href=\"https://coub.com/music/wild-ire\">Wild Ire</a></b>");
    assert_eq!(answer.button.as_deref(), Some("Displaying 7 results for 'hello'"));
    assert_eq!(answer.next_offset.as_deref(), Some("2"));
}

#[test]
fn songs_and_artists_without_music_are_left_out_and_paths_are_encoded() {
    let music = ",\"music\":{\"id\":\"hello/анжелика\",\"title\":\"Анжелика\",\"artist_title\":null,\
                 \"artist_id\":\"hello\"}";
    let body = page_of(
        1,
        &[
            item(1, ",\"music\":null"),
            item(2, music),
            item(3, ",\"music\":{\"id\":null,\"title\":\"x\",\"artist_title\":\"y\",\"artist_id\":null}"),
            item(4, music),
        ],
    );
    let tracks = run(&coub::TRACKS, "q", "", &body);
    assert_eq!(tracks.results.len(), 1);
    assert_eq!(tracks.results[0].title, "Анжелика hello");
    assert_eq!(
        tracks.results[0].url.as_deref(),
        Some("https://coub.com/music/hello/%D0%B0%D0%BD%D0%B6%D0%B5%D0%BB%D0%B8%D0%BA%D0%B0")
    );
    assert_eq!(tracks.next_offset, None);
    let artists = run(&coub::ARTISTS, "q", "", &body);
    assert_eq!(ids(&artists), ["coub artists 1 0 hello"]);
    assert_eq!(artists.results[0].title, "hello");
    assert_eq!(artists.results[0].url.as_deref(), Some("https://coub.com/music/hello"));
}

#[test]
fn a_response_of_the_wrong_shape_is_changed() {
    let sites: [&dyn Site; 4] = [&coub::V2, &coub::TRACKS, &coub::ARTISTS, &coub::COUB];
    for site in sites {
        let bodies =
            ["", "<html>captcha</html>", "[]", "{}", "{\"coubs\":\"x\"}", "{\"coubs\":[{\"title\":\"no id\"}]}"];
        for body in bodies {
            assert_eq!(failure(site, &reply(200, body)), Failure::Changed, "{body}");
        }
    }
}

#[test]
fn http_errors_map_to_failures() {
    assert_eq!(failure(&coub::V2, &reply(429, "")), Failure::RateLimited);
    assert_eq!(failure(&coub::TRACKS, &reply(403, "")), Failure::Blocked);
    assert_eq!(failure(&coub::ARTISTS, &reply(401, "")), Failure::Blocked);
    assert_eq!(failure(&coub::COUB, &reply(502, "")), Failure::Network);
    assert_eq!(failure(&coub::V2, &reply(404, "{\"status\":\"not_found\"}")), Failure::Changed);
}

#[test]
fn the_registry_names_the_four_providers() {
    for (category, provider) in [(11, 1), (11, 2), (11, 3), (11, 32)] {
        let site = providers::site(category, provider).expect("registered");
        assert_eq!(site.key(), None);
    }
}
