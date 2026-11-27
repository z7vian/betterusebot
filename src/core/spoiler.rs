//! No SPOILERs Bot (category 4, provider 4): a text posted through inline mode that opens in the bot with a tap.

use super::answer::{Answer, Article, Content, Post};
use super::screen::{Button, Style};
use super::texts;

/// Starts the result id and the callback data of a spoiler post.
pub const PREFIX: &str = "spoilme^";
/// The callback data of the placeholder, which no row id can match.
const PENDING: &str = "spoilme^wait";
/// Starts the `/start` payload that reveals a spoiler.
pub const START_PREFIX: &str = "spoilme_";
/// The answer to a reveal link whose spoiler is not stored.
pub const MISSING: &str = "❌ This spoiler was not found. The link may be wrong, or the spoiler was never saved.";

const SEND: &str = "Send this message to the required chat";

/// The one result for `text`: a placeholder post that becomes the spoiler once sent.
pub fn answer(text: &str) -> Answer {
    let button = Some(SEND.to_owned());
    if text.is_empty() {
        return Answer { button, ..Answer::default() };
    }
    let key: String = text.chars().take(10).collect();
    let article = Article::new(
        format!("{PREFIX}{key}"),
        "🔒 Prepare and Post Spoiler",
        Content::Text(Post::new("⚠️ Preparing your Spoiler 😴 Please Wait 😪")),
    )
    .description(" ✨ Tap here to send this message to the required chat ")
    .rows(vec![vec![Button::callback("⏳", PENDING).styled(Style::Plain)]]);
    Answer { results: vec![article], button, next_offset: None }
}

/// The post a sent spoiler becomes, with its reveal button.
pub fn posted(owner: i64, first: &str, last: Option<&str>, id: i64) -> (Post, Vec<Vec<Button>>) {
    let post = Post::new(format!("⚠️ {} sent a Spoiler!", texts::mention(owner, first, last)));
    let rows = vec![vec![Button::callback("Tap to reveal", format!("{PREFIX}{id}")).styled(Style::Plain)]];
    (post, rows)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tap {
    /// The stored spoiler with this id.
    Reveal(i64),
    /// The placeholder, before the spoiler is stored.
    Pending,
}

/// Reads a spoiler button's callback data.
pub fn tap(data: &str) -> Option<Tap> {
    if data == PENDING {
        return Some(Tap::Pending);
    }
    data.strip_prefix(PREFIX)?.parse().ok().map(Tap::Reveal)
}

/// The link that opens the bot on spoiler `id`.
pub fn reveal_url(bot: &str, id: i64) -> String {
    format!("https://t.me/{bot}?start={START_PREFIX}{id}")
}

/// The spoiler id in a `/start` payload.
pub fn start_id(payload: &str) -> Option<i64> {
    payload.strip_prefix(START_PREFIX)?.parse().ok()
}
