//! No SPOILERs Bot: stores a spoiler when its inline post is sent, answers its reveal button, and shows it on
//! `/start spoilme_<id>`.

use vaegram::prelude::*;
use vaegram::types::{ChosenInlineResult, InlineMessageId};

use crate::core::query;
use crate::core::spoiler::{self, Tap};
use crate::{State, now, telegram};

/// Turns a sent placeholder into the spoiler post: stores the query and puts the reveal button on the message.
pub async fn posted(state: &State, result: &ChosenInlineResult, id: InlineMessageId) -> Result<()> {
    let text = query::text(&result.query);
    if text.is_empty() {
        return Ok(());
    }
    let user = &result.from_user;
    let spoiler_id = state.store.add_spoiler(user.id, text, now()).map_err(Error::other)?;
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

/// The answer to `/start spoilme_<id>`: the spoiler's text as sent, or a note that it is not stored.
pub async fn reveal(state: &State, msg: &Message, id: i64) -> Result<()> {
    let text = state.store.spoiler(id).map_err(Error::other)?;
    msg.reply(text.as_deref().unwrap_or(spoiler::MISSING)).await?;
    Ok(())
}
