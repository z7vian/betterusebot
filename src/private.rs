//! The private-chat menu: the reply to texts, links, unknown commands, forwards and media, and what its buttons do.

use vaegram::prelude::*;
use vaegram::types::{CallbackOrigin, InputRichMessage, LinkPreviewOptions, Media};

use crate::core::answer::Post;
use crate::core::fileid;
use crate::core::private::{self, Choice, Menu, Rendered};
use crate::{resize, telegram};

/// Answers a private message with its menu, as a reply to it. A reply to the live-photo request is handled by
/// [`resize::live_reply`] instead; messages without a menu, and results the user posted through inline mode, get no
/// answer.
pub async fn message(msg: Message) -> Result<()> {
    if msg.via_bot.is_some() {
        return Ok(());
    }
    if resize::live_reply(&msg).await? {
        return Ok(());
    }
    let Some(menu) = menu(&msg) else {
        return Ok(());
    };
    msg.reply(private::MENU)
        .link_preview_options(LinkPreviewOptions::new().is_disabled(true))
        .reply_markup(telegram::keyboard(&private::rows(menu)))
        .await?;
    Ok(())
}

fn menu(msg: &Message) -> Option<Menu> {
    match msg.media.as_ref() {
        None => (!msg.text().is_empty()).then(|| private::text_menu(msg.text())),
        Some(Media::Photo(_)) => Some(Menu::Photo),
        Some(Media::Document(_) | Media::Video(_) | Media::Animation(_) | Media::VideoNote(_)) => Some(Menu::Document),
        Some(Media::Voice(_) | Media::Audio(_) | Media::Sticker(_)) => Some(Menu::Voice),
        Some(_) => None,
    }
}

/// A file's `file_id`, `file_unique_id` and upload time.
fn file(msg: &Message) -> Option<(&str, &str, i32)> {
    let (file_id, unique, date) = match msg.media.as_ref()? {
        Media::Photo(m) => (&m.file_id, &m.file_unique_id, m.date),
        Media::Document(m) => (&m.file_id, &m.file_unique_id, m.date),
        Media::Video(m) => (&m.file_id, &m.file_unique_id, m.date),
        Media::Animation(m) => (&m.file_id, &m.file_unique_id, m.date),
        Media::VideoNote(m) => (&m.file_id, &m.file_unique_id, m.date),
        Media::Voice(m) => (&m.file_id, &m.file_unique_id, m.date),
        Media::Audio(m) => (&m.file_id, &m.file_unique_id, m.date),
        Media::Sticker(m) => (&m.file_id, &m.file_unique_id, m.date),
        _ => return None,
    };
    Some((file_id.as_str(), unique.as_str(), date))
}

/// A button of a menu message. `Ok(false)` when the press is not one.
pub async fn press(query: &CallbackQuery) -> Result<bool> {
    if !matches!(query.origin, CallbackOrigin::Message { .. }) {
        return Ok(false);
    }
    let Some(choice) = Choice::decode(&query.data) else {
        return Ok(false);
    };
    match choice {
        Choice::Size(size) => resize::resize(query, size).await?,
        Choice::LivePhoto => resize::live_prompt(query).await?,
        Choice::Resize => {
            query.answer().await?;
            let sizes = Some(telegram::keyboard(&private::size_rows()));
            telegram::unchanged(query.edit_message_reply_markup(sizes).await)?;
        }
        choice => {
            // The menu replies to the message it is about; when either is gone the press does nothing.
            match source(query).await? {
                Some(source) => about(query, choice, &source).await?,
                None => query.answer().await?,
            }
        }
    }
    Ok(true)
}

/// The message the menu replies to.
async fn source(query: &CallbackQuery) -> Result<Option<Message>> {
    match query.message().await? {
        Some(menu) => menu.reply_to_message().await,
        None => Ok(None),
    }
}

/// A button that reads the menu's source message.
async fn about(query: &CallbackQuery, choice: Choice, source: &Message) -> Result<()> {
    match choice {
        Choice::Decode => {
            let html = match file(source) {
                Some((file_id, unique, _)) => private::decode_media(file_id, unique),
                None if !source.text().is_empty() => private::decode_text(source.text()),
                None => return query.answer().await,
            };
            query.answer().await?;
            telegram::edit_callback(query, &Post::new(html), None).await
        }
        Choice::Render(render) => {
            let text = source.text();
            if text.is_empty() {
                return query.answer().await;
            }
            let rows = private::rows(private::text_menu(text));
            match private::render(render, text) {
                Rendered::Refused(alert) => query.answer().text(alert).alert().await,
                Rendered::Html(html) => {
                    query.answer().await?;
                    telegram::edit_callback(query, &Post::new(html), Some(&rows)).await
                }
                Rendered::Rich { source: rich, markdown } => {
                    query.answer().await?;
                    let rich = if markdown { InputRichMessage::markdown(rich) } else { InputRichMessage::html(rich) };
                    telegram::unchanged(query.edit_message_text(rich).reply_markup(telegram::keyboard(&rows)).await)
                }
            }
        }
        Choice::DcInfo => {
            let info = file(source).and_then(|(file_id, _, date)| {
                fileid::decode_file_id(file_id).map(|id| private::dc_info(id.dc_id, i64::from(date)))
            });
            query.answer().await?;
            match info {
                Some(html) => telegram::edit_callback(query, &Post::new(html), None).await,
                None => Ok(()),
            }
        }
        Choice::Read => {
            query.answer().await?;
            let url = source.text().trim();
            if !private::is_url(url) {
                return Ok(());
            }
            let preview = LinkPreviewOptions::new().url(url).prefer_large_media(true).show_above_text(true);
            source.reply(url).link_preview_options(preview).await?;
            Ok(())
        }
        Choice::Resize | Choice::Size(_) | Choice::LivePhoto => query.answer().await,
    }
}
