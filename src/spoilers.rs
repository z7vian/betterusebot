//! No SPOILERs Bot: stores a spoiler when its inline post is sent or when a message is answered with `/spoil`,
//! answers its reveal button, and shows it on `/start spoilme_<id>`.

use std::sync::Arc;

use vaegram::prelude::*;
use vaegram::types::{ChosenInlineResult, InlineMessageId, Media};

use crate::core::query;
use crate::core::spoiler::{self, Stored, Tap};
use crate::{State, now, telegram};

/// Turns a sent placeholder into the spoiler post: stores the query and puts the reveal button on the message.
pub async fn posted(state: &State, result: &ChosenInlineResult, id: InlineMessageId) -> Result<()> {
    let text = query::text(&result.query);
    if text.is_empty() {
        return Ok(());
    }
    let user = &result.from_user;
    let spoiler_id = state.store.add_spoiler(user.id, &Stored::plain(text), now()).map_err(Error::other)?;
    let (post, rows) = spoiler::posted(user.id, &user.first_name, user.last_name.as_deref(), spoiler_id);
    telegram::edit_inline(result.client(), id, &post, Some(rows.as_slice())).await
}

/// A spoiler button: the reveal link for a stored spoiler, an empty answer for a placeholder.
pub async fn tap(state: &State, query: &CallbackQuery, tap: Tap) -> Result<()> {
    match tap {
        Tap::Reveal(id) => query.answer().url(spoiler::reveal_url(&state.username, id)).await,
        Tap::Pending => query.answer().await,
    }
}

/// The Telegram file id of the media kinds a spoiler can carry.
fn file_id(media: &Media) -> Option<&str> {
    match media {
        Media::Photo(m) => Some(&m.file_id),
        Media::Document(m) => Some(&m.file_id),
        Media::Animation(m) => Some(&m.file_id),
        Media::Audio(m) => Some(&m.file_id),
        Media::Video(m) => Some(&m.file_id),
        Media::VideoNote(m) => Some(&m.file_id),
        Media::Voice(m) => Some(&m.file_id),
        Media::Sticker(m) => Some(&m.file_id),
        _ => None,
    }
}

/// `/spoil` as a reply: stores the replied message's text, formatting and media as a spoiler and sends back a post
/// to forward. Without a reply it explains how to use it.
pub async fn spoil(state: Arc<State>, msg: Message) -> Result<()> {
    let Some(user) = msg.from_user.as_deref() else {
        return Ok(());
    };
    let (html, media) = match msg.reply_to_message().await? {
        Some(replied) => (replied.html_text(), replied.media),
        None => match msg.external_reply.as_deref() {
            Some(external) if external.media.is_none() => {
                msg.reply(spoiler::OTHER_CHAT).await?;
                return Ok(());
            }
            Some(external) => (String::new(), external.media.clone()),
            None => {
                msg.reply(spoiler::HOWTO).await?;
                return Ok(());
            }
        },
    };
    let file = media.as_ref().and_then(file_id);
    let stored = if media.is_some() && file.is_none() { None } else { Stored::message(&html, file) };
    let Some(stored) = stored else {
        msg.reply(spoiler::UNSUPPORTED).await?;
        return Ok(());
    };
    let id = state.store.add_spoiler(user.id, &stored, now()).map_err(Error::other)?;
    let (post, rows) = spoiler::shared(user.id, &user.first_name, user.last_name.as_deref(), id, &state.username);
    let sent = msg
        .answer(post.html.as_str())
        .html()
        .link_preview_options(telegram::preview(&post.preview))
        .reply_markup(telegram::keyboard(&rows))
        .await?;
    sent.reply(spoiler::SHARE_NOTE).await?;
    Ok(())
}

/// The answer to `/start spoilme_<id>`: the spoiler as it was stored, with its media, or a note that it is not
/// stored.
pub async fn reveal(state: &State, msg: &Message, id: i64) -> Result<()> {
    let Some(stored) = state.store.spoiler(id).map_err(Error::other)? else {
        msg.reply(spoiler::MISSING).await?;
        return Ok(());
    };
    match stored.file_id {
        Some(file) => {
            let send = msg.client().send_cached_media(msg.chat.id, file).reply_to(msg.id);
            if stored.text.is_empty() {
                send.await?;
            } else {
                send.caption(stored.text.as_str()).html().await?;
            }
        }
        None if stored.html => {
            msg.reply(stored.text.as_str()).html().await?;
        }
        None => {
            msg.reply(stored.text.as_str()).await?;
        }
    }
    Ok(())
}
