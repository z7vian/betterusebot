//! No SPOILERs Bot (category 4, provider 4): a text posted through inline mode that opens in the bot with a tap.

use super::answer::{Answer, Article, Content, Post};
use super::icons;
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
/// The answer to `/spoil` that is not a reply to a message.
pub const HOWTO: &str = "🤫 To hide a message as a spoiler, send or paste it here, then reply to it with /spoil.\n\nIt can \
                         be text with bold, italics and links, or a photo, video, GIF, audio, voice note, document or \
                         sticker with a caption. You get a spoiler post to forward to any chat: whoever taps it sees \
                         the message exactly as you sent it.";
/// The line under a freshly made spoiler post.
pub const SHARE_NOTE: &str = "👆 Forward this message to any chat. Whoever taps \"Tap to reveal\" sees your message \
                              exactly as you sent it.";
/// The answer to `/spoil` as a reply to a message that holds nothing to hide.
pub const UNSUPPORTED: &str = "❌ I can't hide that kind of message. Reply with /spoil to text, or to a photo, video, \
                               GIF, audio, voice note, document or sticker.";
/// The answer to `/spoil` as a reply, from another chat, to a message that carries no media: Telegram does not pass
/// its text on.
pub const OTHER_CHAT: &str = "❌ Telegram doesn't pass me the text of a message from another chat. Send or forward the \
                              message here, then reply to it with /spoil.";

/// What a spoiler shows when revealed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stored {
    /// The text, or the caption when there is a file.
    pub text: String,
    /// Whether `text` is Telegram HTML (a spoiler made with `/spoil`) rather than plain text (an inline post).
    pub html: bool,
    /// The Telegram file id of the photo, video, document or other media the spoiler carries.
    pub file_id: Option<String>,
}

impl Stored {
    /// A text typed after `@bot 4 4`, shown as written.
    pub fn plain(text: &str) -> Stored {
        Stored { text: text.to_owned(), html: false, file_id: None }
    }

    /// A message to hide: its text or caption as HTML and its media file. `None` when it has neither.
    pub fn message(html: &str, file_id: Option<&str>) -> Option<Stored> {
        let html = html.trim();
        if html.is_empty() && file_id.is_none() {
            return None;
        }
        Some(Stored { text: html.to_owned(), html: true, file_id: file_id.map(str::to_owned) })
    }
}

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
    .thumb(icons::SPOILER)
    .rows(vec![vec![Button::callback("⏳", PENDING).styled(Style::Plain)]]);
    Answer { results: vec![article], button, next_offset: None }
}

/// The post a sent spoiler becomes, with its reveal button.
pub fn posted(owner: i64, first: &str, last: Option<&str>, id: i64) -> (Post, Vec<Vec<Button>>) {
    let post = Post::new(format!("⚠️ {} sent a Spoiler!", texts::mention(owner, first, last)));
    let rows = vec![vec![Button::callback("Tap to reveal", format!("{PREFIX}{id}")).styled(Style::Plain)]];
    (post, rows)
}

/// The spoiler post `/spoil` sends: a link button, which still works once the post is forwarded to another chat.
pub fn shared(owner: i64, first: &str, last: Option<&str>, id: i64, bot: &str) -> (Post, Vec<Vec<Button>>) {
    let post = Post::new(format!("⚠️ {} sent a Spoiler!", texts::mention(owner, first, last)));
    (post, vec![vec![Button::url("Tap to reveal", reveal_url(bot, id))]])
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
