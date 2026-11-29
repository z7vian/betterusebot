//! Settings: the process environment first, then the `KEY=VALUE` lines of a `.env` file.

use std::collections::HashMap;
use std::ffi::OsString;

/// The store region used when `BOT_REGION` is not set.
pub const DEFAULT_REGION: &str = "in";

pub struct Config {
    /// Two-letter store region, lowercase (`in`, `us`), from `BOT_REGION`.
    pub region: String,
    values: HashMap<String, String>,
}

impl Config {
    /// Reads `path` (a missing file counts as empty) and the process environment, which wins.
    pub fn load(path: &str) -> Config {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        Config::new(&text, std::env::vars_os().filter_map(utf8))
    }

    /// Builds the settings from the text of a `.env` file and `environment` pairs, which win over the file.
    pub fn new(file: &str, environment: impl IntoIterator<Item = (String, String)>) -> Config {
        let mut values: HashMap<String, String> = file
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .filter_map(|line| line.split_once('='))
            .map(|(key, value)| (key.trim().to_owned(), unquote(value.trim()).to_owned()))
            .collect();
        values.extend(environment);
        let region = values
            .get("BOT_REGION")
            .map(|r| r.trim().to_ascii_lowercase())
            .filter(|r| !r.is_empty())
            .unwrap_or_else(|| DEFAULT_REGION.to_owned());
        Config { region, values }
    }

    /// The value of `name`, when it is set and not empty.
    pub fn key(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str).filter(|value| !value.is_empty())
    }

    /// The value of `name`, or an error that says where to set it.
    pub fn need(&self, name: &str) -> Result<&str, String> {
        self.key(name).ok_or_else(|| format!("{name} is not set; put it in .env or the environment"))
    }

    /// Whether `name` is switched on: `1`, `true` or `yes`.
    pub fn flag(&self, name: &str) -> bool {
        self.key(name).is_some_and(|value| matches!(value.trim(), "1" | "true" | "yes"))
    }

    /// Whether providers without their key may scrape the site's own pages instead, from `SCRAPERS`; off by default
    /// because those pages' terms forbid it.
    pub fn scrapers(&self) -> bool {
        self.flag("SCRAPERS")
    }

    /// The private channel the bot stores the files it makes in, from `STORAGE_CHAT_ID` (`-100…`); without it each
    /// user's own chat with the bot is used.
    pub fn storage_chat(&self) -> Option<i64> {
        self.key("STORAGE_CHAT_ID")?.trim().parse().ok()
    }
}

/// An environment pair, when both halves are valid UTF-8.
fn utf8((key, value): (OsString, OsString)) -> Option<(String, String)> {
    Some((key.into_string().ok()?, value.into_string().ok()?))
}

fn unquote(value: &str) -> &str {
    value
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .or_else(|| value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
        .unwrap_or(value)
}
