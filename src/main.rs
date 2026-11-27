use std::error::Error;
use std::sync::Arc;

use betterusebot::cache::Cache;
use betterusebot::config::Config;
use betterusebot::fetch::Fetch;
use betterusebot::providers::Searches;
use betterusebot::store::Store;
use betterusebot::{State, register};
use vaegram::Client;
use vaegram::types::BotCommand;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let config = Config::load(".env");
    let token = config.need("BOT_TOKEN")?.to_owned();
    let api_id: i32 = config.need("VAEGRAM_API_ID")?.parse().map_err(|_| "VAEGRAM_API_ID is not a number")?;
    let api_hash = config.need("VAEGRAM_API_HASH")?.to_owned();
    let fetch = Fetch::new()?;

    std::fs::create_dir_all("data")?;
    let store = Store::open("data/betterusebot.db")?;
    let mut builder = Client::builder("betterusebot", api_id, api_hash).bot_token(token).workdir("data");
    if config.key("BOT_IPV6").is_some_and(|value| matches!(value.trim(), "1" | "true" | "yes")) {
        builder = builder.ipv6();
    }
    let app = builder.start().await?;
    let username = app.get_me().await?.username.ok_or("the bot account has no username")?;
    app.set_bot_commands([
        BotCommand::new("start", "Check if bot is online"),
        BotCommand::new("help", "How to use me"),
        BotCommand::new("settings", "Change your Settings"),
        BotCommand::new("info", "Guess when an account was created"),
        BotCommand::new("spoil", "Reply to a message to hide it as a spoiler"),
        BotCommand::new("privacy", "What the bot stores"),
        BotCommand::new("developer_info", "About Bot"),
    ])
    .await?;

    let state = State { store, username, config, fetch, cache: Cache::default(), searches: Searches::default() };
    register(&app, Arc::new(state));
    app.run_until_signal().await?;
    Ok(())
}
