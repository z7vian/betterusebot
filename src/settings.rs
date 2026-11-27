//! `/settings` and the presses on its buttons, in private chats and on menus posted through inline mode.

use std::sync::Arc;

use vaegram::prelude::*;
use vaegram::types::LinkPreviewOptions;

use crate::core::answer::Post;
use crate::core::callback::Press;
use crate::core::catalog;
use crate::core::settings::{Choice, NOT_YOURS, UPDATED, WAIT, menu};
use crate::{State, telegram};

pub async fn command(state: Arc<State>, msg: Message) -> Result<()> {
    let Some(user) = msg.from_user.as_deref() else {
        return Ok(());
    };
    let choice = state.store.choice(user.id).map_err(Error::other)?;
    let screen = menu(choice, None, user.id);
    msg.reply(screen.text)
        .html()
        .link_preview_options(LinkPreviewOptions::new().is_disabled(true))
        .reply_markup(telegram::keyboard(&screen.rows))
        .await?;
    Ok(())
}

/// A category, Go Back or provider press. Only the user whose menu it is may press it.
pub async fn press(state: &State, query: &CallbackQuery, press: Press) -> Result<()> {
    let owner = press.owner();
    if owner != query.from_user.id {
        return query.answer().text(NOT_YOURS).alert().await;
    }
    let (toast, choice, open) = match press {
        Press::Category { category, .. } => (WAIT, state.store.choice(owner).map_err(Error::other)?, category),
        Press::Provider { category, provider, .. } => {
            if catalog::provider(category, provider).is_none() {
                return query.answer().await;
            }
            let choice = Choice { category, provider };
            state.store.set_choice(owner, choice).map_err(Error::other)?;
            (UPDATED, Some(choice), Some(category))
        }
    };
    query.answer().text(toast).await?;
    let screen = menu(choice, open, owner);
    telegram::edit_callback(query, &Post::new(screen.text), Some(screen.rows.as_slice())).await
}
