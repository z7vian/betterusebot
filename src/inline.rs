//! Inline mode: the category menu, the provider lists, and searches with the user's provider; plus what happens
//! after a Utilities or generation result is sent and when a Utilities button is pressed.

use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use vaegram::prelude::*;
use vaegram::raw::{base, functions, types};
use vaegram::types::{
    ChosenInlineResult, InlineMessageId, InlineQueryResult, InlineQueryResultCachedSticker, InlineQueryResultsButton,
    Media, Sticker,
};

use crate::core::answer::{Answer, Post, Preview, START_PARAM};
use crate::core::catalog::{CategoryId, ProviderId};
use crate::core::query::{self, Ask};
use crate::core::settings::{self, DEFAULT};
use crate::core::utilities::{self, Asker, Followup, MorseAudio, PostLink, Roll, RollSet, RollSticker};
use crate::core::{contacts, formatting, letmebot, spoiler};
use crate::{State, generation, now, providers, spoilers, telegram, uploads};

/// The prefix of generation result ids.
const GEN_PREFIX: &str = "gen^";
/// The Utilities provider.
const UTILITIES: (CategoryId, ProviderId) = (4, 36);
/// How long a currency rate or a link may take.
const WEB_TIMEOUT: Duration = Duration::from_secs(8);
/// How long loading the coin, dice and dart stickers may hold up an answer.
const ROLLS_TIMEOUT: Duration = Duration::from_secs(4);
/// How long loaded stickers are reused, and how soon a load that found none is tried again.
const ROLLS_KEEP: Duration = Duration::from_secs(24 * 3600);
const ROLLS_RETRY: Duration = Duration::from_secs(600);

/// Loaded stickers with when they were loaded.
type Loaded = Option<(Instant, Arc<Rolls>)>;

/// The coin, dice and dart stickers, with when they were loaded.
static ROLLS: LazyLock<tokio::sync::Mutex<Loaded>> = LazyLock::new(Default::default);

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
    if (category, provider) == UTILITIES {
        state.searches.cancel(owner);
        let answer = utilities::answer(text, roll(request.id), &asker(&request.from_user));
        return with_stickers(&request, answer).await;
    }
    if let Some(answer) = offline(&state, category, provider, text) {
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
fn offline(state: &State, category: CategoryId, provider: ProviderId, text: &str) -> Option<Answer> {
    let answer = match (category, provider) {
        (4, 4) => spoiler::answer(text),
        (4, 75) => contacts::answer(),
        (6, 81) => letmebot::answer(text),
        (7, 1) => generation::answer(state, text),
        (9, 1..=5) => formatting::answer(provider, text),
        _ => return None,
    };
    Some(answer)
}

/// Sends the Utilities answer with the coin, dice and dart stickers before their texts, as the original does; a
/// sticker that could not be loaded is left out.
async fn with_stickers(request: &InlineQuery, answer: Answer) -> Result<()> {
    let rolls = if answer.results.is_empty() { Arc::default() } else { rolls(request.client()).await };
    let mut results: Vec<InlineQueryResult> = Vec::with_capacity(answer.results.len() + 3);
    for article in answer.results {
        if let Some(pick) = utilities::roll_sticker(&article.id) {
            if let Some(sticker) = rolls.find(&pick) {
                results.push(InlineQueryResultCachedSticker::new(sticker).id(pick.id).into());
            }
        }
        results.push(telegram::article(article));
    }
    let mut reply = request.answer(results).cache_time(0).personal();
    if let Some(text) = answer.button {
        reply = reply.button(InlineQueryResultsButton::start(text, START_PARAM));
    }
    reply.await
}

/// The coin sticker of [`utilities::COIN_SET`] and the faces of Telegram's 🎲 and 🎯 dice.
#[derive(Default)]
struct Rolls {
    coin: Vec<Sticker>,
    dice: Vec<Sticker>,
    dart: Vec<Sticker>,
}

impl Rolls {
    fn find(&self, pick: &RollSticker) -> Option<&Sticker> {
        let stickers = match pick.set {
            RollSet::Coin => &self.coin,
            RollSet::Dice => &self.dice,
            RollSet::Dart => &self.dart,
        };
        stickers.iter().find(|s| s.emoji.as_deref().is_some_and(|e| e.replace('\u{fe0f}', "") == pick.emoji))
    }

    fn is_empty(&self) -> bool {
        self.coin.is_empty() && self.dice.is_empty() && self.dart.is_empty()
    }
}

/// The stickers, loaded once a day; a load that found none is tried again after ten minutes.
async fn rolls(client: &Client) -> Arc<Rolls> {
    let mut slot = ROLLS.lock().await;
    if let Some((loaded, rolls)) = slot.as_ref() {
        let keep = if rolls.is_empty() { ROLLS_RETRY } else { ROLLS_KEEP };
        if loaded.elapsed() < keep {
            return Arc::clone(rolls);
        }
    }
    let load = async {
        let (coin, dice, dart) = tokio::join!(coin(client), dice_set(client, "🎲"), dice_set(client, "🎯"));
        Rolls { coin, dice, dart }
    };
    let rolls = Arc::new(tokio::time::timeout(ROLLS_TIMEOUT, load).await.unwrap_or_default());
    *slot = Some((Instant::now(), Arc::clone(&rolls)));
    rolls
}

async fn coin(client: &Client) -> Vec<Sticker> {
    match client.get_sticker_set(utilities::COIN_SET).await {
        Ok(set) => set.stickers.into_iter().filter(|s| s.emoji.as_deref() == Some("🪙")).collect(),
        Err(e) => {
            eprintln!("coin sticker: {e}");
            Vec::new()
        }
    }
}

/// The stickers of Telegram's set for the dice `emoji`: its name comes from `messages.getStickerSet` with
/// `inputStickerSetDice`, which vaegram has no method for, then the set loads by name.
async fn dice_set(client: &Client, emoji: &str) -> Vec<Sticker> {
    let dice = types::InputStickerSetDice { emoticon: emoji.to_owned() };
    let request = functions::messages::GetStickerSet {
        stickerset: base::InputStickerSet::InputStickerSetDice(Box::new(dice)),
        hash: 0,
    };
    let name = match client.invoke(&request).await {
        Ok(base::messages::StickerSet::StickerSet(set)) => {
            let base::StickerSet::StickerSet(raw) = &set.set;
            raw.short_name.clone()
        }
        Ok(_) => return Vec::new(),
        Err(e) => {
            eprintln!("{emoji} stickers: {e}");
            return Vec::new();
        }
    };
    match client.get_sticker_set(&name).await {
        Ok(set) => set.stickers,
        Err(e) => {
            eprintln!("{emoji} stickers: {e}");
            Vec::new()
        }
    }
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
    let asker = asker(&result.from_user);
    let Some(followup) = utilities::chosen(&result.result_id, text, &asker, &state.username, now()) else {
        return Ok(());
    };
    follow_up(&state, result.client(), id, result.from_user.id, text, followup).await
}

async fn follow_up(
    state: &State,
    client: &Client,
    id: InlineMessageId,
    user: i64,
    text: &str,
    followup: Followup,
) -> Result<()> {
    let post = match followup {
        Followup::Edit(post) => post,
        Followup::Keyboard(rows) => {
            return telegram::unchanged(client.edit_inline_reply_markup(id, Some(telegram::keyboard(&rows))).await);
        }
        Followup::StickerSet { name, owner } => match client.get_sticker_set(&name).await {
            Ok(set) if owner => utilities::sticker_set_owner(&name, set.id),
            Ok(set) => {
                let emojis: Vec<String> = set.stickers.into_iter().filter_map(|s| s.emoji).collect();
                utilities::sticker_set_emoji(&name, &set.title, &emojis)
            }
            Err(e) if e.is("STICKERSET_INVALID") => utilities::sticker_set_missing(&name),
            Err(e) => return Err(e),
        },
        Followup::Morse { caption, audio } => {
            if morse_audio(state, client, &id, user, &caption, &audio).await {
                return Ok(());
            }
            caption
        }
        Followup::Currency(conversion) => {
            let response = state.fetch.send(&utilities::rate_request(&conversion), WEB_TIMEOUT).await;
            utilities::converted(text, &conversion, response.as_ref().map_err(|failure| *failure))
        }
        Followup::Expand(link) => utilities::expanded(&link, state.fetch.final_url(&link, WEB_TIMEOUT).await),
        Followup::ChannelPost(link) => match channel_post(client, &id, &link).await {
            Some(post) => post,
            None => return Ok(()),
        },
    };
    telegram::edit_inline(client, id, &post, None).await
}

/// Shows the Morse code as audio, stored through `user`'s chat or the storage channel; `false` when the code is
/// empty or Telegram refused, and the caption alone should be shown.
async fn morse_audio(
    state: &State,
    client: &Client,
    id: &InlineMessageId,
    user: i64,
    caption: &Post,
    audio: &MorseAudio,
) -> bool {
    if audio.code.is_empty() {
        return false;
    }
    let wav = utilities::morse_wav(&audio.code);
    let seconds = utilities::morse_seconds(&audio.code);
    let kind = uploads::Kind::Audio { title: &audio.title, performer: &audio.performer, seconds };
    let Some(stored) = uploads::upload(state, client, user, &wav, &audio.file_name, kind).await else {
        return false;
    };
    match uploads::show(client, id.clone(), &stored, caption).await {
        Ok(()) => true,
        Err(e) => {
            eprintln!("morse audio: {e}");
            false
        }
    }
}

/// Copies the public channel post into the message. `None` once it is shown, else the text that says why not.
async fn channel_post(client: &Client, id: &InlineMessageId, link: &PostLink) -> Option<Post> {
    let message = match client.get_messages(link.channel.as_str(), &[link.id]).await {
        Ok(mut found) => found.pop().flatten(),
        Err(e) => return Some(utilities::channel_post_failed(link, &error_name(&e))),
    };
    let Some(message) = message else {
        return Some(utilities::channel_post_missing(link));
    };
    match copy(client, id.clone(), &message).await {
        Ok(true) => None,
        Ok(false) => Some(utilities::channel_post_missing(link)),
        Err(e) => Some(utilities::channel_post_failed(link, &error_name(&e))),
    }
}

/// Turns the message into a copy of `message`; `Ok(false)` when it holds nothing an inline message can show.
async fn copy(client: &Client, id: InlineMessageId, message: &Message) -> Result<bool> {
    let html = message.html_text();
    let media = match &message.media {
        Some(Media::Photo(photo)) => InputMedia::photo(photo),
        Some(Media::Video(video)) => InputMedia::video(video),
        Some(Media::Animation(animation)) => InputMedia::animation(animation),
        Some(Media::Audio(audio)) => InputMedia::audio(audio),
        Some(Media::Voice(voice)) => InputMedia::voice(voice),
        Some(Media::Document(document)) => InputMedia::document(document),
        Some(_) => return Ok(false),
        None if html.trim().is_empty() => return Ok(false),
        None => {
            telegram::edit_inline(client, id, &Post::new(html).preview(Preview::Auto), None).await?;
            return Ok(true);
        }
    };
    telegram::unchanged(client.edit_inline_media(id, media.caption(html.as_str()).html()).await)?;
    Ok(true)
}

/// Telegram's name for the error, such as `CHANNEL_PRIVATE`, or the error itself when it is not Telegram's.
fn error_name(e: &Error) -> String {
    e.rpc().map_or_else(|| e.to_string(), |rpc| rpc.name.clone())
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
