use std::collections::HashMap;
use std::error::Error;
use std::sync::Arc;

use betterusebot::store::Store;
use betterusebot::{State, register};
use vaegram::Client;
use vaegram::types::BotCommand;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let env = Env::load(".env");
    let token = env.need("BOT_TOKEN")?;
    let api_id: i32 = env.need("VAEGRAM_API_ID")?.parse().map_err(|_| "VAEGRAM_API_ID is not a number")?;
    let api_hash = env.need("VAEGRAM_API_HASH")?;

    std::fs::create_dir_all("data")?;
    let store = Store::open("data/betterusebot.db")?;
    let app = Client::builder("betterusebot", api_id, api_hash).bot_token(token).workdir("data").start().await?;
    let username = app.get_me().await?.username.ok_or("the bot account has no username")?;
    app.set_bot_commands([
        BotCommand::new("start", "Check if bot is online"),
        BotCommand::new("help", "How to use me"),
        BotCommand::new("settings", "Change your Settings"),
        BotCommand::new("info", "Guess when an account was created"),
        BotCommand::new("privacy", "What the bot stores"),
        BotCommand::new("developer_info", "About Bot"),
    ])
    .await?;

    register(&app, Arc::new(State { store, username }));
    app.run_until_signal().await?;
    Ok(())
}

/// Settings from the environment, falling back to `KEY=VALUE` lines of a `.env` file.
struct Env {
    file: HashMap<String, String>,
}

impl Env {
    fn load(path: &str) -> Env {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let file = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .filter_map(|line| line.split_once('='))
            .map(|(key, value)| (key.trim().to_owned(), unquote(value.trim()).to_owned()))
            .collect();
        Env { file }
    }

    fn need(&self, key: &str) -> Result<String, String> {
        std::env::var(key)
            .ok()
            .or_else(|| self.file.get(key).cloned())
            .filter(|value| !value.is_empty())
            .ok_or_else(|| format!("{key} is not set; put it in .env or the environment"))
    }
}

fn unquote(value: &str) -> &str {
    value
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .or_else(|| value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
        .unwrap_or(value)
}
