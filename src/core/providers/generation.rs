//! Text and image generation (7, 1) through any API that serves `POST /chat/completions` and
//! `POST /images/generations` in the common format. Typing offers a text answer and an image; nothing is generated
//! until a result is chosen. The posted message then shows `⏳` until the API answers, and is edited to the answer or
//! the photo.

use serde::Deserialize;
use serde_json::json;

use super::{Failure, Request, Response};
use crate::core::answer::{Answer, Article, Content, Post, escape};
use crate::core::screen::Button;

pub const NAME: &str = "AI Generation";
/// The button above the offered results.
pub const BUTTON: &str = "AI Tools";
pub const TEXT_ID: &str = "gen^text";
pub const IMAGE_ID: &str = "gen^image";
/// Requests one user may make per day when `GEN_DAILY_LIMIT` is not set.
pub const DEFAULT_DAILY_LIMIT: u32 = 20;

/// Longest message text, counted in UTF-16 units, which is never fewer than the characters Telegram counts.
const TEXT_UNITS: usize = 4096;
const CAPTION_UNITS: usize = 1024;
const MAX_TOKENS: u32 = 1024;
const SYSTEM: &str = "Answer in plain text without Markdown. Keep the answer short unless the user asks for detail.";
const IMAGE_DATA: &str =
    "The image service sent a file instead of a link, and a message sent inline can only show an image from a link.";

/// The API settings from `.env`.
#[derive(Clone, Copy, Debug)]
pub struct Setup<'a> {
    /// `GEN_BASE_URL`, such as `https://api.openai.com/v1`.
    pub base_url: &'a str,
    pub api_key: &'a str,
    pub text_model: &'a str,
    /// `None` offers no image.
    pub image_model: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Image,
}

/// What the posted message becomes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Edit(Post),
    /// A photo Telegram fetches from `url`.
    Photo {
        url: String,
        caption: Post,
    },
}

/// The kind of a chosen result, or `None` when the result is not one of ours.
pub fn kind(result_id: &str) -> Option<Kind> {
    match result_id {
        TEXT_ID => Some(Kind::Text),
        IMAGE_ID => Some(Kind::Image),
        _ => None,
    }
}

/// The offered results: text always, image when an image model is set. `setup` `None` gives no results.
pub fn answer(setup: Option<&Setup<'_>>, query: &str) -> Answer {
    let Some(setup) = setup else {
        return Answer { button: Some(format!("{NAME}: {}", Failure::NoKey.text())), ..Answer::default() };
    };
    let query = query.trim();
    let mut results = Vec::new();
    if !query.is_empty() {
        results.push(offer(TEXT_ID, &format!("Text Generation • {}", setup.text_model), "TEXT to TEXT", query));
        if let Some(model) = setup.image_model {
            results.push(offer(IMAGE_ID, &format!("Image Generation • {model}"), "TEXT to IMAGE", query));
        }
    }
    Answer { results, button: Some(BUTTON.to_owned()), next_offset: None }
}

/// A result posting `⏳ <query>` with one `⏳` button, so the message gets an inline message id to edit.
fn offer(id: &str, title: &str, description: &str, query: &str) -> Article {
    let post = Post::new(format!("⏳ {}", escape(query)));
    Article::new(id, title, Content::Text(post)).description(description).rows(vec![vec![Button::callback("⏳", id)]])
}

/// The API request for `prompt`; `None` when `kind` is an image and no image model is set.
pub fn request(setup: &Setup<'_>, kind: Kind, prompt: &str) -> Option<Request> {
    let (path, body) = match kind {
        Kind::Text => (
            "chat/completions",
            json!({
                "model": setup.text_model,
                "messages": [
                    {"role": "system", "content": SYSTEM},
                    {"role": "user", "content": prompt},
                ],
                "max_tokens": MAX_TOKENS,
            }),
        ),
        Kind::Image => {
            let model = setup.image_model?;
            ("images/generations", json!({"model": model, "prompt": prompt, "n": 1, "response_format": "url"}))
        }
    };
    let url = format!("{}/{path}", setup.base_url.trim_end_matches('/'));
    Some(
        Request::post(url, body.to_string())
            .header("Authorization", format!("Bearer {}", setup.api_key))
            .header("Content-Type", "application/json"),
    )
}

#[derive(Deserialize)]
struct Chat {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: Message,
}

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    refusal: Option<String>,
}

#[derive(Deserialize)]
struct Images {
    data: Vec<Image>,
}

#[derive(Deserialize)]
struct Image {
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    b64_json: Option<String>,
}

fn failure(status: u16) -> Option<Failure> {
    match status {
        200..=299 => None,
        429 => Some(Failure::RateLimited),
        400 | 401 | 403 => Some(Failure::Blocked),
        500..=599 => Some(Failure::Network),
        _ => Some(Failure::Changed),
    }
}

/// The answer text of a chat completion.
pub fn parse_text(response: &Response) -> Result<String, Failure> {
    if let Some(failure) = failure(response.status) {
        return Err(failure);
    }
    let chat: Chat = serde_json::from_slice(&response.body).map_err(|_| Failure::Changed)?;
    let message = &chat.choices.first().ok_or(Failure::Changed)?.message;
    let text = [message.content.as_deref(), message.refusal.as_deref()]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|text| !text.is_empty());
    text.map(str::to_owned).ok_or(Failure::Changed)
}

/// The image link of an image generation; `Ok(None)` when the API sent the image itself instead of a link.
pub fn parse_image(response: &Response) -> Result<Option<String>, Failure> {
    if let Some(failure) = failure(response.status) {
        return Err(failure);
    }
    let images: Images = serde_json::from_slice(&response.body).map_err(|_| Failure::Changed)?;
    let image = images.data.into_iter().next().ok_or(Failure::Changed)?;
    match (image.url, image.b64_json) {
        (Some(url), _) if url.starts_with("https://") || url.starts_with("http://") => Ok(Some(url)),
        (_, Some(data)) if !data.is_empty() => Ok(None),
        _ => Err(Failure::Changed),
    }
}

/// What the posted message becomes after the API answered `response`, or failed.
pub fn finish(kind: Kind, prompt: &str, response: Result<&Response, Failure>) -> Outcome {
    let response = match response {
        Ok(response) => response,
        Err(failure) => return Outcome::Edit(failed(kind, prompt, failure)),
    };
    match kind {
        Kind::Text => match parse_text(response) {
            Ok(text) => Outcome::Edit(text_post(prompt, &text)),
            Err(failure) => Outcome::Edit(failed(kind, prompt, failure)),
        },
        Kind::Image => match parse_image(response) {
            Ok(Some(url)) => Outcome::Photo { url, caption: caption(prompt) },
            Ok(None) => Outcome::Edit(notice(kind, prompt, IMAGE_DATA)),
            Err(failure) => Outcome::Edit(failed(kind, prompt, failure)),
        },
    }
}

/// The prompt and the answer, each in a collapsed quote, the answer cut to fit one message.
pub fn text_post(prompt: &str, answer: &str) -> Post {
    let prompt = cut(prompt, CAPTION_UNITS);
    let used = units("💭 \n🤖 ") + units(&prompt);
    let answer = cut(answer, TEXT_UNITS - used);
    Post::new(format!(
        "<blockquote expandable>💭 {}</blockquote>\n<blockquote expandable>🤖 {}</blockquote>",
        escape(&prompt),
        escape(&answer)
    ))
}

/// The caption of a generated photo: the prompt in a collapsed quote.
pub fn caption(prompt: &str) -> Post {
    let prompt = cut(prompt, CAPTION_UNITS - units("🤔 "));
    Post::new(format!("<blockquote expandable>🤔 {}</blockquote>", escape(&prompt)))
}

/// The text after a failed request.
pub fn failed(kind: Kind, prompt: &str, failure: Failure) -> Post {
    let text = match failure {
        Failure::Timeout => "The AI service took too long. Try again.",
        Failure::RateLimited => "The AI service is busy. Try again later.",
        Failure::Blocked => "The AI service refused this request.",
        Failure::Changed => "The AI service sent an answer the bot cannot read.",
        Failure::NoKey => "AI Generation is not available yet.",
        Failure::Network => "The AI service cannot be reached. Try again later.",
    };
    notice(kind, prompt, text)
}

/// The text when the user has used all of today's requests.
pub fn limit_reached(kind: Kind, prompt: &str, limit: u32) -> Post {
    notice(kind, prompt, &format!("You have used all {limit} AI requests for today. Try again tomorrow (UTC)."))
}

/// The text when Telegram could not load the generated photo.
pub fn photo_failed(prompt: &str) -> Post {
    notice(Kind::Image, prompt, "Telegram could not load the generated image. Try again.")
}

/// The prompt in a collapsed quote, then `⚠️ <text>`.
fn notice(kind: Kind, prompt: &str, text: &str) -> Post {
    let mark = match kind {
        Kind::Text => "💭",
        Kind::Image => "🤔",
    };
    let prompt = cut(prompt, CAPTION_UNITS);
    Post::new(format!("<blockquote expandable>{mark} {}</blockquote>\n⚠️ {}", escape(&prompt), escape(text)))
}

/// `GEN_DAILY_LIMIT`, or [`DEFAULT_DAILY_LIMIT`] when it is missing or not a number.
pub fn daily_limit(value: Option<&str>) -> u32 {
    value.and_then(|v| v.trim().parse().ok()).unwrap_or(DEFAULT_DAILY_LIMIT)
}

/// The UTC day number of a unix time, for the daily limit.
pub fn day(now_unix: i64) -> i64 {
    now_unix.div_euclid(86_400)
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `text` trimmed, cut to at most `max` UTF-16 units with `…` at the end when cut.
fn cut(text: &str, max: usize) -> String {
    let text = text.trim();
    if units(text) <= max {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut used = 1;
    for c in text.chars() {
        used += c.len_utf16();
        if used > max {
            break;
        }
        out.push(c);
    }
    out.push('…');
    out
}
