//! The bot's own messages, in Telegram HTML.

use super::answer::{Preview, escape};
use super::created;
use super::icons;
use super::screen::{Button, Screen, Style};

pub const REPO: &str = "https://github.com/z7vian/betterusebot";
pub const ISSUES: &str = "https://github.com/z7vian/betterusebot/issues";

pub const INFO_PROMPT: &str = "Select your required option 🔽";
pub const INFO_PLACEHOLDER: &str = "😝😝 Select the appropriate option now 😜";
pub const HIDE_KEYBOARD: &str = "🔽 Hide Keyboard 🔽";
pub const KEYBOARD_GONE: &str = "The keyboard is gone! /info if you need it again.";

pub const PRIVACY: &str = "— Bot stores your user id with the search provider you pick in /settings.\n— Bot stores \
                           the text of each spoiler you post, with your user id and the time you posted it.\n— The \
                           images it generates for you and the Morse code audio it makes are stored on Telegram once \
                           (in the bot's private storage channel when it has one, else briefly in your chat with the \
                           bot, then deleted there), so they can be shown in your chats.\n— Links \
                           you expand are opened by the bot's server; currency conversions ask frankfurter.dev for \
                           the rate.\n— Nothing else is stored.\n— /developer_info";

/// A user's name as the bot shows it: first and last name with one space between, even when there is no last name.
pub fn full_name(first: &str, last: Option<&str>) -> String {
    format!("{first} {}", last.unwrap_or_default())
}

/// The user's name linked to their profile.
pub fn mention(user_id: i64, first: &str, last: Option<&str>) -> String {
    format!("<a href=\"tg://user?id={user_id}\">{}</a>", escape(&full_name(first, last)))
}

fn search_row() -> Vec<Button> {
    vec![Button::switch_inline("🔍", true).styled(Style::Plain), Button::switch_inline("🌐", false)]
}

/// The answer to `/start`.
pub fn welcome(user_id: i64, first: &str, last: Option<&str>) -> Screen {
    let text = format!(
        "👋 {}! <i>this is the bot, that Telegram <b>deserves</b>, but not the one that it <b>needs</b>, right \
         now!</i>. \n\ncheck 👉 /settings 👈 to Get Started, 😉 configuring this <b>Telegram Bot</b>, to suit your \
         needs.\n\n<blockquote expandable><b>Use /help to find out how to use me to my full potential</b></blockquote>",
        mention(user_id, first, last)
    );
    Screen { text, preview: Preview::Off, rows: vec![vec![Button::url("Source Code", REPO)], search_row()] }
}

/// The answer to `/help`; `bot` is the bot's username.
pub fn help(user_id: i64, first: &str, last: Option<&str>, bot: &str) -> Screen {
    let text = format!(
        "👋 {name}! The main objective of this bot is to search different websites, right from inside your Telegram \
         Chat. \n(just type <code>@{bot}</code> and <code>your query</code>).\n\n<blockquote expandable>— <i>You can \
         either</i>: <b>Set your default search provider via /settings command</b>. </blockquote>\n<blockquote \
         expandable>— You can start typing and prefix <code>your query</code> with appropriate search number (e.g.,  \
         <code>@{bot} 4 36 hello</code>) to use a specific provider <tg-spoiler>Utilities</tg-spoiler> on the fly, as \
         shown and updated in the description as you type.</blockquote>\n<blockquote expandable>— /info - Guess when \
         a Telegram account was created: share a user with the keyboard it shows.</blockquote>\n<blockquote \
         expandable>— <b>To post spoiler content in other chats</b>\n\n<b>Text based Spoilers</b>\n    — \
         <code>@{bot} 4 4 Hold that door!</code>\n\n<b>Message based Spoilers</b>\n    — Send me the message to \
         hide (text with formatting, or media with a caption)\n    — Reply to it here with /spoil\n    — Forward the \
         post I send to any chat\n</blockquote>\n<blockquote expandable>— <b>These commands are also \
         supported:</b>:\n    — /start - Check if bot is online\n    — /privacy - View the <b>MANDATORY</b> Bot \
         Privacy Policy\n    — /developer_info - About Bot\n    — /help - Sends this message; I'll tell you more \
         about myself!\n\n    — /settings - Change your Settings\n</blockquote>\n\nThis bot was created by a team of \
         master minds. for any issues / bugs / suggestions, 👉 contact @{bot} /developer_info.",
        name = mention(user_id, first, last),
    );
    let rows = vec![vec![Button::url("Report BRoken Functions", ISSUES)], search_row()];
    Screen { text, preview: Preview::Image(icons::HELP.to_owned()), rows }
}

/// The answer to `/developer_info`; `bot` is the bot's username.
pub fn developer_info(bot: &str) -> String {
    format!(
        "📌 About @{bot}\n〰️〰️〰️〰️〰️〰️〰️〰️〰️〰️〰️\n\n<b>This bot is open source</b>, written in Rust on the \
         <a href=\"https://crates.io/crates/vaegram\">vaegram</a> Telegram library.\nSource code: <a \
         href=\"{REPO}\">github.com/z7vian/betterusebot</a>"
    )
}

/// The answer for one user shared from the `/info` keyboard: their name and a guess of when they joined Telegram.
pub fn shared_user(user_id: i64, first: Option<&str>, last: Option<&str>, now_unix: i64) -> String {
    let name = first.map_or_else(|| user_id.to_string(), |first| full_name(first, last));
    format!(
        "<a href=\"tg://user?id={user_id}\">{}</a>\nApproximately {}",
        escape(&name),
        created::describe(user_id, now_unix)
    )
}
