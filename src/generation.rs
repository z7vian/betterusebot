//! Text and image generation: offers a text answer and an image for the query, and makes the chosen one by editing
//! the posted message once the API answers.

use std::time::Duration;

use vaegram::prelude::*;
use vaegram::types::{ChosenInlineResult, FileSource, InlineMessageId};

use crate::config::Config;
use crate::core::answer::{Answer, Post};
use crate::core::providers::Failure;
use crate::core::providers::generation::{self, Outcome, Setup};
use crate::core::query;
use crate::{State, now, telegram, uploads};

/// How long an answer may take; image models are slow.
const TIMEOUT: Duration = Duration::from_secs(60);

fn setup(config: &Config) -> Option<Setup<'_>> {
    Some(Setup {
        base_url: config.key("GEN_BASE_URL")?,
        api_key: config.key("GEN_API_KEY")?,
        text_model: config.key("GEN_TEXT_MODEL")?,
        image_model: config.key("GEN_IMAGE_MODEL"),
    })
}

/// The offered results for `query`, or none with a "not available yet" button when the API is not configured.
pub fn answer(state: &State, query: &str) -> Answer {
    generation::answer(setup(&state.config).as_ref(), query)
}

/// A result was sent: within the user's daily limit, asks the API and edits the message to its answer.
pub async fn chosen(state: &State, client: &Client, result: &ChosenInlineResult) -> Result<()> {
    let (Some(kind), Some(id)) = (generation::kind(&result.result_id), result.inline_message_id.clone()) else {
        return Ok(());
    };
    let prompt = query::text(&result.query);
    if prompt.is_empty() {
        return Ok(());
    }
    let Some(request) = setup(&state.config).and_then(|setup| generation::request(&setup, kind, prompt)) else {
        return edit(client, id, &generation::failed(kind, prompt, Failure::NoKey)).await;
    };
    let limit = generation::daily_limit(state.config.key("GEN_DAILY_LIMIT"));
    let day = generation::day(now());
    if !state.store.spend_generation(result.from_user.id, day, limit).map_err(Error::other)? {
        return edit(client, id, &generation::limit_reached(kind, prompt, limit)).await;
    }
    let response = state.fetch.send(&request, TIMEOUT).await;
    match generation::finish(kind, prompt, response.as_ref().map_err(|failure| *failure)) {
        Outcome::Edit(post) => edit(client, id, &post).await,
        Outcome::Photo { url, caption } => photo(client, id, url, &caption, prompt).await,
        Outcome::PhotoData { data, caption } => {
            stored(state, client, id, result.from_user.id, &data, &caption, prompt).await
        }
    }
}

/// Replaces the message with `post` and removes the `⏳` button.
async fn edit(client: &Client, id: InlineMessageId, post: &Post) -> Result<()> {
    telegram::edit_inline(client, id, post, None).await
}

/// Turns the message into the photo at `url`, which Telegram fetches itself; a photo it cannot load becomes a
/// failure text.
async fn photo(client: &Client, id: InlineMessageId, url: String, caption: &Post, prompt: &str) -> Result<()> {
    let Ok(file) = FileSource::url(url) else {
        return edit(client, id, &generation::photo_failed(prompt)).await;
    };
    let media = InputMedia::photo(file).caption(caption.html.as_str()).html();
    match client.edit_inline_media(id.clone(), media).await {
        Ok(()) => Ok(()),
        Err(e) if e.is("MESSAGE_NOT_MODIFIED") => Ok(()),
        Err(_) => edit(client, id, &generation::photo_failed(prompt)).await,
    }
}

/// Turns the message into a photo the API sent as a file, by storing it first.
async fn stored(
    state: &State,
    client: &Client,
    id: InlineMessageId,
    user: i64,
    data: &[u8],
    caption: &Post,
    prompt: &str,
) -> Result<()> {
    let Some(file) = uploads::upload(state, client, user, data, "image.jpg", uploads::Kind::Photo).await else {
        return edit(client, id, &generation::photo_failed(prompt)).await;
    };
    match uploads::show(client, id.clone(), &file, caption).await {
        Ok(()) => Ok(()),
        Err(_) => edit(client, id, &generation::photo_failed(prompt)).await,
    }
}
