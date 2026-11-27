//! Turns the plain data of `core` into vaegram requests.

use vaegram::prelude::*;
use vaegram::types::{
    InlineMessageId, InlineQueryResult, InlineQueryResultArticle, InlineQueryResultsButton, InputMessageContent,
    InputRichMessage, LinkPreviewOptions,
};

use crate::core::answer::{Answer, Article, Content, Post, Preview, START_PARAM};
use crate::core::screen::{Action, Button, Style};
use crate::core::utilities::{self, InlineId};

pub fn button(button: &Button) -> InlineKeyboardButton {
    let text = button.text.as_str();
    let raw = match &button.action {
        Action::Callback(data) => InlineKeyboardButton::callback(text, data),
        Action::Url(url) => InlineKeyboardButton::url(text, url),
        Action::SwitchInline { query, here: true } => {
            InlineKeyboardButton::switch_inline_query_current_chat(text, query)
        }
        Action::SwitchInline { query, here: false } => InlineKeyboardButton::switch_inline_query(text, query),
    };
    match button.style {
        Style::Plain => raw,
        Style::Primary => raw.style(ButtonStyle::Primary),
        Style::Success => raw.style(ButtonStyle::Success),
        Style::Danger => raw.style(ButtonStyle::Danger),
    }
}

pub fn keyboard(rows: &[Vec<Button>]) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(rows.iter().map(|row| row.iter().map(button).collect::<Vec<_>>()))
}

pub fn preview(preview: &Preview) -> LinkPreviewOptions {
    match preview {
        Preview::Off => LinkPreviewOptions::new().is_disabled(true),
        Preview::Auto => LinkPreviewOptions::new(),
        Preview::Url(url) => LinkPreviewOptions::new().url(url),
    }
}

pub fn content(content: Content) -> InputMessageContent {
    match content {
        Content::Text(post) => InputMessageContent::html(post.html).link_preview_options(preview(&post.preview)),
        Content::Contact { phone, first_name } => InputMessageContent::contact(phone, first_name),
        Content::Rich { source, markdown: true } => InputMessageContent::Rich(InputRichMessage::markdown(source)),
        Content::Rich { source, markdown: false } => InputMessageContent::Rich(InputRichMessage::html(source)),
    }
}

pub fn article(article: Article) -> InlineQueryResult {
    let mut result = InlineQueryResultArticle::new(article.title, content(article.content)).id(article.id);
    if let Some(description) = article.description {
        result = result.description(description);
    }
    if let Some(url) = article.url {
        result = result.url(url);
    }
    if let Some(thumb) = article.thumb {
        result = result.thumbnail(thumb);
    }
    if !article.rows.is_empty() {
        result = result.reply_markup(keyboard(&article.rows));
    }
    result.into()
}

/// Answers an inline query: never cached, personal, with the button that opens the bot.
pub async fn answer_inline(query: &InlineQuery, answer: Answer) -> Result<()> {
    let results: Vec<InlineQueryResult> = answer.results.into_iter().map(article).collect();
    let mut request = query.answer(results).cache_time(0).personal();
    if let Some(text) = answer.button {
        request = request.button(InlineQueryResultsButton::start(text, START_PARAM));
    }
    if let Some(offset) = answer.next_offset {
        request = request.next_offset(offset);
    }
    request.await
}

/// Treats an edit that changed nothing as done.
pub fn unchanged<T>(result: Result<T>) -> Result<()> {
    match result {
        Ok(_) => Ok(()),
        Err(e) if e.is("MESSAGE_NOT_MODIFIED") => Ok(()),
        Err(e) => Err(e),
    }
}

/// Replaces the text of the pressed message; `rows` `None` removes its keyboard.
pub async fn edit_callback(query: &CallbackQuery, post: &Post, rows: Option<&[Vec<Button>]>) -> Result<()> {
    let mut edit = query.edit_message_text(post.html.as_str()).html().link_preview_options(preview(&post.preview));
    if let Some(rows) = rows {
        edit = edit.reply_markup(keyboard(rows));
    }
    unchanged(edit.await)
}

/// Replaces the text of a message sent through inline mode; `rows` `None` removes its keyboard.
pub async fn edit_inline(
    client: &Client,
    id: InlineMessageId,
    post: &Post,
    rows: Option<&[Vec<Button>]>,
) -> Result<()> {
    let mut edit = client.edit_inline_text(id, post.html.as_str()).html().link_preview_options(preview(&post.preview));
    if let Some(rows) = rows {
        edit = edit.reply_markup(keyboard(rows));
    }
    unchanged(edit.await)
}

/// The parts of an inline message id, read from its Bot API string.
pub fn inline_id(id: &InlineMessageId) -> Option<InlineId> {
    decode_inline_id(&id.to_string())
}

/// Reads a Bot API `inline_message_id`, little-endian: dc id, owner id, message id, access hash in the 24-byte
/// layout; dc id, packed id, access hash in the 20-byte one.
pub fn decode_inline_id(text: &str) -> Option<InlineId> {
    let bytes = utilities::base64_decode(text, true)?;
    let word = |at: usize| i32::from_le_bytes(bytes[at..at + 4].try_into().unwrap_or_default());
    let long = |at: usize| i64::from_le_bytes(bytes[at..at + 8].try_into().unwrap_or_default());
    match bytes.len() {
        24 => Some(InlineId::Long { dc_id: word(0), owner_id: long(4), id: word(12), access_hash: long(16) }),
        20 => Some(InlineId::Short { dc_id: word(0), id: long(4), access_hash: long(12) }),
        _ => None,
    }
}
