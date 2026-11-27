//! A Telegram inline search and toolbox bot.

pub mod cache;
pub mod commands;
pub mod config;
pub mod core;
pub mod fetch;
pub mod generation;
pub mod info;
pub mod inline;
pub mod private;
pub mod providers;
pub mod resize;
pub mod settings;
pub mod spoilers;
pub mod store;
pub mod telegram;
pub mod uploads;

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use vaegram::prelude::*;

use crate::core::callback::Press;
use crate::core::spoiler;
use crate::core::texts;
use crate::store::Store;

/// What every handler shares.
pub struct State {
    pub store: Store,
    /// The bot's own username, without `@`.
    pub username: String,
    pub config: config::Config,
    pub fetch: fetch::Fetch,
    pub cache: cache::Cache,
    pub searches: providers::Searches,
}

/// Registers every handler. Messages are answered in private chats only; inline mode and the buttons of posted
/// messages work everywhere. The first matching message handler wins, so the menu comes after every command.
pub fn register(app: &Client, state: Arc<State>) {
    let private = filters::private;
    let shared = || Arc::clone(&state);
    app.on_message(private() & filters::command("start"), with(shared(), commands::start));
    app.on_message(private() & filters::command("help"), with(shared(), commands::help));
    app.on_message(private() & filters::command("privacy"), commands::privacy);
    app.on_message(private() & filters::command("developer_info"), with(shared(), commands::developer_info));
    app.on_message(private() & filters::command("settings"), with(shared(), settings::command));
    app.on_message(private() & filters::command("spoil"), with(shared(), spoilers::spoil));
    app.on_message(private() & filters::command("info"), info::command);
    app.on_message(private() & filters::users_shared(), info::users_shared);
    app.on_message(private() & filters::create(|m: &Message| m.text() == texts::HIDE_KEYBOARD), info::hide);
    let menu = filters::text()
        | filters::photo()
        | filters::document()
        | filters::video()
        | filters::animation()
        | filters::video_note()
        | filters::voice()
        | filters::audio()
        | filters::sticker();
    app.on_message(private() & filters::incoming() & menu, private::message);
    app.on_inline_query(filters::all(), with(shared(), inline::query));
    app.on_chosen_inline_result(filters::all(), with(shared(), inline::chosen));
    app.on_callback_query(filters::all(), with(state, callback));
    app.on_error(|e| async move { eprintln!("{:?} handler failed: {}", e.kind, e.error) });
}

/// A handler that gets the shared state with each update.
fn with<T, F, Fut>(state: Arc<State>, handler: F) -> impl Fn(T) -> Fut + Send + Sync + 'static
where
    T: 'static,
    F: Fn(Arc<State>, T) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<()>> + Send + 'static,
{
    move |update| handler(Arc::clone(&state), update)
}

/// Every button press: the settings menu, spoilers, the private-chat menu, then the Utilities tools; anything else
/// gets an empty answer.
async fn callback(state: Arc<State>, query: CallbackQuery) -> Result<()> {
    if let Some(press) = Press::decode(&query.data) {
        return settings::press(&state, &query, press).await;
    }
    if let Some(tap) = spoiler::tap(&query.data) {
        return spoilers::tap(&state, &query, tap).await;
    }
    if private::press(&query).await? {
        return Ok(());
    }
    if inline::press(&query).await? {
        return Ok(());
    }
    query.answer().await
}

/// The current time in unix seconds.
pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}
