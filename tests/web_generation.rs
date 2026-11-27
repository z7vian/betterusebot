use betterusebot::core::answer::{Article, Content};
use betterusebot::core::providers::generation::{self, Kind, Outcome, Picture, Setup};
use betterusebot::core::providers::{Failure, Method, Response};
use betterusebot::core::screen::Action;

const SETUP: Setup<'static> = Setup {
    base_url: "https://api.example.com/v1/",
    api_key: "test-key",
    text_model: "small-chat",
    image_model: Some("fast-image"),
};

fn reply(status: u16, body: &str) -> Response {
    Response { status, headers: Vec::new(), body: body.as_bytes().to_vec() }
}

fn html(article: &Article) -> &str {
    match &article.content {
        Content::Text(post) => &post.html,
        other => panic!("not a text result: {other:?}"),
    }
}

fn edited(outcome: Outcome) -> String {
    match outcome {
        Outcome::Edit(post) => post.html,
        other => panic!("expected a text edit, got {other:?}"),
    }
}

fn body(request: &betterusebot::core::providers::Request) -> serde_json::Value {
    serde_json::from_slice(request.body.as_deref().unwrap()).unwrap()
}

#[test]
fn without_settings_nothing_is_offered() {
    let answer = generation::answer(None, "hello");
    assert!(answer.results.is_empty());
    assert_eq!(answer.button.as_deref(), Some("AI Generation: not available yet"));
}

#[test]
fn a_query_offers_text_and_image_each_with_a_waiting_button() {
    let answer = generation::answer(Some(&SETUP), " a <b>cat</b> ");
    assert_eq!(answer.button.as_deref(), Some("AI Tools"));
    assert_eq!(answer.next_offset, None);
    let ids: Vec<&str> = answer.results.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, ["gen^text", "gen^image"]);
    let text = &answer.results[0];
    assert_eq!(text.title, "Text Generation • small-chat");
    assert_eq!(text.description.as_deref(), Some("TEXT to TEXT"));
    assert_eq!(html(text), "⏳ a &lt;b&gt;cat&lt;/b&gt;");
    let image = &answer.results[1];
    assert_eq!(image.title, "Image Generation • fast-image");
    assert_eq!(image.description.as_deref(), Some("TEXT to IMAGE"));
    for article in &answer.results {
        assert_eq!(article.rows.len(), 1);
        assert_eq!(article.rows[0].len(), 1);
        assert_eq!(article.rows[0][0].text, "⏳");
        assert_eq!(article.rows[0][0].action, Action::Callback(article.id.clone()));
    }
}

#[test]
fn without_an_image_model_only_text_is_offered() {
    let setup = Setup { image_model: None, ..SETUP };
    let answer = generation::answer(Some(&setup), "hello");
    let ids: Vec<&str> = answer.results.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, ["gen^text"]);
    assert!(generation::request(&setup, Kind::Image, "hello").is_none());
    assert!(generation::answer(Some(&SETUP), "  ").results.is_empty());
}

#[test]
fn chosen_ids_name_their_kind() {
    assert_eq!(generation::kind("gen^text"), Some(Kind::Text));
    assert_eq!(generation::kind("gen^image"), Some(Kind::Image));
    assert_eq!(generation::kind("gen^51"), None);
    assert_eq!(generation::kind("letme_google"), None);
}

#[test]
fn text_requests_post_a_chat_completion_with_a_bearer_key() {
    let request = generation::request(&SETUP, Kind::Text, "why is the sky blue?").unwrap();
    assert_eq!(request.method, Method::Post);
    assert_eq!(request.url, "https://api.example.com/v1/chat/completions");
    assert!(request.headers.contains(&("Authorization".to_owned(), "Bearer test-key".to_owned())));
    assert!(request.headers.contains(&("Content-Type".to_owned(), "application/json".to_owned())));
    assert_eq!(request.keep_secs, 0);
    let body = body(&request);
    assert_eq!(body["model"], "small-chat");
    assert_eq!(body["messages"][0]["role"], "system");
    assert_eq!(body["messages"][1]["role"], "user");
    assert_eq!(body["messages"][1]["content"], "why is the sky blue?");
    assert!(body["max_tokens"].as_u64().unwrap() > 0);
}

#[test]
fn image_requests_ask_for_a_link() {
    let request = generation::request(&SETUP, Kind::Image, "a red apple").unwrap();
    assert_eq!(request.url, "https://api.example.com/v1/images/generations");
    assert!(request.headers.contains(&("Authorization".to_owned(), "Bearer test-key".to_owned())));
    let body = body(&request);
    assert_eq!(body["model"], "fast-image");
    assert_eq!(body["prompt"], "a red apple");
    assert_eq!(body["n"], 1);
    assert_eq!(body["response_format"], "url");
}

#[test]
fn a_chat_completion_becomes_the_prompt_and_the_answer() {
    let response = reply(200, include_str!("fixtures/generation/chat.json"));
    assert_eq!(generation::parse_text(&response).as_deref(), Ok("Hello! How are you today?"));
    assert_eq!(
        edited(generation::finish(Kind::Text, "Say <hi>", Ok(&response))),
        "<blockquote expandable>💭 Say &lt;hi&gt;</blockquote>\n\
         <blockquote expandable>🤖 Hello! How are you today?</blockquote>"
    );
}

#[test]
fn a_long_answer_is_cut_to_one_message() {
    let answer = "a".repeat(5000);
    let html = generation::text_post("q", &answer).html;
    let cut = html.split("🤖 ").nth(1).unwrap().strip_suffix("</blockquote>").unwrap();
    assert!(cut.ends_with('…'));
    let visible = "💭 q\n🤖 ".encode_utf16().count() + cut.encode_utf16().count();
    assert_eq!(visible, 4096);
}

#[test]
fn an_image_link_becomes_a_photo_with_the_prompt_as_caption() {
    let response = reply(200, include_str!("fixtures/generation/image_url.json"));
    let url = "https://media.pollinations.ai/efc2e00f0efff74dd70a3f5615f794dc6541e515e63c8384932fd59502a40063";
    assert_eq!(generation::parse_image(&response), Ok(Picture::Url(url.to_owned())));
    let Outcome::Photo { url: photo, caption } = generation::finish(Kind::Image, "a red & apple", Ok(&response)) else {
        panic!("not a photo");
    };
    assert_eq!(photo, url);
    assert_eq!(caption.html, "<blockquote expandable>🤔 a red &amp; apple</blockquote>");
}

#[test]
fn an_image_sent_as_data_is_decoded_for_the_storage_channel() {
    let response = reply(200, include_str!("fixtures/generation/image_b64.json"));
    let Ok(Picture::Data(data)) = generation::parse_image(&response) else { panic!("image data expected") };
    assert_eq!(data[..4], [0xFF, 0xD8, 0xFF, 0xE1]);
    let Outcome::PhotoData { data: photo, caption } = generation::finish(Kind::Image, "a red apple", Ok(&response))
    else {
        panic!("photo data expected")
    };
    assert_eq!(photo, data);
    assert_eq!(caption.html, "<blockquote expandable>🤔 a red apple</blockquote>");
    let inline = reply(200, r#"{"data":[{"b64_json":"data:image/png;base64,aGVsbG8="}]}"#);
    assert_eq!(generation::parse_image(&inline), Ok(Picture::Data(b"hello".to_vec())));
}

#[test]
fn refusals_and_errors_map_to_failures() {
    let unauthorized = reply(401, include_str!("fixtures/generation/error_401.json"));
    assert_eq!(generation::parse_text(&unauthorized), Err(Failure::Blocked));
    assert_eq!(generation::parse_image(&unauthorized), Err(Failure::Blocked));
    assert_eq!(generation::parse_text(&reply(429, "{}")), Err(Failure::RateLimited));
    assert_eq!(generation::parse_text(&reply(503, "busy")), Err(Failure::Network));
    let html = edited(generation::finish(Kind::Text, "hi", Ok(&unauthorized)));
    assert_eq!(html, "<blockquote expandable>💭 hi</blockquote>\n⚠️ The AI service refused this request.");
    let html = edited(generation::finish(Kind::Image, "hi", Err(Failure::Timeout)));
    assert_eq!(html, "<blockquote expandable>🤔 hi</blockquote>\n⚠️ The AI service took too long. Try again.");
}

#[test]
fn bad_shapes_are_changed() {
    for body in ["<html>oops</html>", "{}", r#"{"choices":[]}"#, r#"{"choices":[{"message":{"content":"  "}}]}"#] {
        assert_eq!(generation::parse_text(&reply(200, body)), Err(Failure::Changed), "{body}");
    }
    for body in ["<html>oops</html>", r#"{"data":[]}"#, r#"{"data":[{"url":"ftp://x"}]}"#, r#"{"data":[{}]}"#] {
        assert_eq!(generation::parse_image(&reply(200, body)), Err(Failure::Changed), "{body}");
    }
    let broken = reply(200, r#"{"data":[{"b64_json":"!!!"}]}"#);
    assert_eq!(generation::parse_image(&broken), Err(Failure::Changed));
    assert_eq!(generation::parse_text(&reply(404, "{}")), Err(Failure::Changed));
}

#[test]
fn a_refusal_is_shown_as_the_answer() {
    let body = r#"{"choices":[{"message":{"content":null,"refusal":"I can't help with that."}}]}"#;
    assert_eq!(generation::parse_text(&reply(200, body)).as_deref(), Ok("I can't help with that."));
}

#[test]
fn the_daily_limit_defaults_to_twenty_and_days_are_utc() {
    assert_eq!(generation::daily_limit(None), 20);
    assert_eq!(generation::daily_limit(Some(" 5 ")), 5);
    assert_eq!(generation::daily_limit(Some("many")), 20);
    assert_eq!(generation::day(86_399), 0);
    assert_eq!(generation::day(86_400), 1);
    assert_eq!(generation::day(-1), -1);
    assert_eq!(
        generation::limit_reached(Kind::Text, "hi", 5).html,
        "<blockquote expandable>💭 hi</blockquote>\n⚠️ You have used all 5 AI requests for today. Try again tomorrow \
         (UTC)."
    );
}
