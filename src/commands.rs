//! `/start`, `/help`, `/privacy` and `/developer_info`.

use std::sync::Arc;

use vaegram::prelude::*;
use vaegram::types::LinkPreviewOptions;

use crate::State;
use crate::core::screen::Screen;
use crate::core::{spoiler, texts};
use crate::{spoilers, telegram};

fn no_preview() -> LinkPreviewOptions {
    LinkPreviewOptions::new().is_disabled(true)
}

async fn reply_screen(msg: &Message, screen: Screen) -> Result<()> {
    msg.reply(screen.text)
        .html()
        .link_preview_options(telegram::preview(&screen.preview))
        .reply_markup(telegram::keyboard(&screen.rows))
        .await?;
    Ok(())
}

/// `/start`, `/start help` and `/start inline` greet; `/start spoilme_<id>` reveals a spoiler; other payloads get
/// no answer.
pub async fn start(state: Arc<State>, msg: Message) -> Result<()> {
    let payload = msg.command().map(|c| c.rest().to_owned()).unwrap_or_default();
    match payload.as_str() {
        "" | "help" | "inline" => {
            let Some(user) = msg.from_user.as_deref() else {
                return Ok(());
            };
            reply_screen(&msg, texts::welcome(user.id, &user.first_name, user.last_name.as_deref())).await
        }
        other => match spoiler::start_id(other) {
            Some(id) => spoilers::reveal(&state, &msg, id).await,
            None => Ok(()),
        },
    }
}

pub async fn help(state: Arc<State>, msg: Message) -> Result<()> {
    let Some(user) = msg.from_user.as_deref() else {
        return Ok(());
    };
    let screen = texts::help(user.id, &user.first_name, user.last_name.as_deref(), &state.username);
    reply_screen(&msg, screen).await
}

pub async fn privacy(msg: Message) -> Result<()> {
    msg.reply(texts::PRIVACY).html().link_preview_options(no_preview()).await?;
    Ok(())
}

pub async fn developer_info(state: Arc<State>, msg: Message) -> Result<()> {
    msg.reply(texts::developer_info(&state.username)).html().link_preview_options(no_preview()).await?;
    Ok(())
}
