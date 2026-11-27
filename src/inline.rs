//! Inline mode: the category menu, the provider lists, and searches with the user's provider; plus what happens
//! after a Utilities or generation result is sent and when a Utilities button is pressed.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use vaegram::prelude::*;
use vaegram::types::{ChosenInlineResult, InlineMessageId};

use crate::core::answer::Answer;
use crate::core::catalog::{CategoryId, ProviderId};
use crate::core::query::{self, Ask};
use crate::core::settings::{self, DEFAULT};
use crate::core::utilities::{self, Asker, Followup, Roll};
use crate::core::{contacts, formatting, letmebot, spoiler};
use crate::{State, generation, now, providers, spoilers, telegram};

/// The prefix of generation result ids.
const GEN_PREFIX: &str = "gen^";

/// Answers an inline query. A web search runs as its own task, which the same user's next query cancels; a
/// cancelled search gets no answer, since the client has already moved on.
pub async fn query(state: Arc<State>, request: InlineQuery) -> Result<()> {
    let owner = request.from_user.id;
    let choice = state.store.choice(owner).map_err(Error::other)?;
    let (category, provider, text) = match query::parse(&request.query) {
        Ask::Categories => return at_once(&state, &request, settings::categories_answer(choice, owner)).await,
        Ask::Providers(category) => {
            let answer = settings::providers_answer(choice, category, owner);
            return at_once(&state, &request, answer).await;
        }
        Ask::Named { category, provider, text } => (category, provider, text),
        Ask::Default(text) => {
            let choice = choice.unwrap_or(DEFAULT);
            (choice.category, choice.provider, text)
        }
    };
    if let Some(answer) = offline(&state, category, provider, text, &request) {
        return at_once(&state, &request, answer).await;
    }
    let search = {
        let state = Arc::clone(&state);
        let text = text.to_owned();
        let offset = request.offset.clone();
        async move { providers::search(&state, category, provider, &text, &offset).await }
    };
    match state.searches.latest(owner, search).await {
        Some(answer) => telegram::answer_inline(&request, answer).await,
        None => Ok(()),
    }
}

/// Sends an answer that needed no request, cancelling the user's older search.
async fn at_once(state: &State, request: &InlineQuery, answer: Answer) -> Result<()> {
    state.searches.cancel(request.from_user.id);
    telegram::answer_inline(request, answer).await
}

/// The answer of a provider that needs no web request; `None` for web providers.
fn offline(
    state: &State,
    category: CategoryId,
    provider: ProviderId,
    text: &str,
    request: &InlineQuery,
) -> Option<Answer> {
    let answer = match (category, provider) {
        (4, 4) => spoiler::answer(text),
        (4, 36) => utilities::answer(text, roll(request.id), &asker(&request.from_user)),
        (4, 75) => contacts::answer(),
        (6, 81) => letmebot::answer(text),
        (7, 1) => generation::answer(state, text),
        (9, 1..=5) => formatting::answer(provider, text),
        _ => return None,
    };
    Some(answer)
}

fn asker(user: &User) -> Asker<'_> {
    Asker { id: user.id, first_name: &user.first_name, last_name: user.last_name.as_deref() }
}

/// Coin, dice and dart for one answer, from the clock and the query id.
fn roll(query_id: i64) -> Roll {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let clock = u64::try_from(nanos & u128::from(u64::MAX)).unwrap_or_default();
    let mut seed = clock ^ u64::from_ne_bytes(query_id.to_ne_bytes());
    let dice = face(&mut seed);
    let dart = face(&mut seed);
    Roll { heads: next(&mut seed) & 1 == 1, dice, dart }
}

fn face(seed: &mut u64) -> u8 {
    u8::try_from(next(seed) % 6).unwrap_or_default() + 1
}

/// One step of splitmix64.
fn next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A result was sent: generation answers, spoilers store their text, Utilities tools finish their post.
pub async fn chosen(state: Arc<State>, result: ChosenInlineResult) -> Result<()> {
    if result.result_id.starts_with(GEN_PREFIX) {
        return generation::chosen(&state, result.client(), &result).await;
    }
    let Some(id) = result.inline_message_id.clone() else {
        return Ok(());
    };
    if result.result_id.starts_with(spoiler::PREFIX) {
        return spoilers::posted(&state, &result, id).await;
    }
    let text = query::text(&result.query);
    let Some(followup) = utilities::chosen(&result.result_id, text, &asker(&result.from_user), now()) else {
        return Ok(());
    };
    follow_up(result.client(), id, followup).await
}

async fn follow_up(client: &Client, id: InlineMessageId, followup: Followup) -> Result<()> {
    match followup {
        Followup::Edit(post) => telegram::edit_inline(client, id, &post, None).await,
        Followup::Keyboard(rows) => {
            telegram::unchanged(client.edit_inline_reply_markup(id, Some(telegram::keyboard(&rows))).await)
        }
        Followup::StickerSet { name, owner } => {
            let post = match client.get_sticker_set(&name).await {
                Ok(set) if owner => utilities::sticker_set_owner(&name, set.id),
                Ok(set) => {
                    let emojis: Vec<String> = set.stickers.into_iter().filter_map(|s| s.emoji).collect();
                    utilities::sticker_set_emoji(&name, &set.title, &emojis)
                }
                Err(e) if e.is("STICKERSET_INVALID") => utilities::sticker_set_missing(&name),
                Err(e) => return Err(e),
            };
            telegram::edit_inline(client, id, &post, None).await
        }
    }
}

/// A Utilities button. `Ok(false)` when the press is not one.
pub async fn press(query: &CallbackQuery) -> Result<bool> {
    let inline = query.inline_message_id().and_then(telegram::inline_id);
    let Some(reply) = utilities::press(&query.data, inline.as_ref()) else {
        return Ok(false);
    };
    let mut answer = query.answer();
    if let Some(toast) = reply.toast {
        answer = answer.text(toast);
    }
    if reply.alert {
        answer = answer.alert();
    }
    answer.await?;
    match (reply.edit, reply.rows) {
        (Some(post), rows) => telegram::edit_callback(query, &post, rows.as_deref()).await?,
        (None, Some(rows)) => {
            let markup = Some(telegram::keyboard(&rows));
            telegram::unchanged(query.edit_message_reply_markup(markup).await)?;
        }
        (None, None) => {}
    }
    Ok(true)
}
