//! `/info`: a keyboard that asks Telegram for users or chats; a shared user gets a guess of when they joined.

use vaegram::prelude::*;
use vaegram::types::{ChatPrivileges, KeyboardButtonRequestChat, KeyboardButtonRequestUsers, ServiceAction};

use crate::core::texts::{self, HIDE_KEYBOARD, INFO_PLACEHOLDER, INFO_PROMPT, KEYBOARD_GONE};
use crate::now;

fn users(text: &str, request: KeyboardButtonRequestUsers) -> KeyboardButton {
    KeyboardButton::new(text).request_users(request.max_quantity(10).request_name(true))
}

fn chat(text: &str, request: KeyboardButtonRequestChat) -> KeyboardButton {
    KeyboardButton::new(text).request_chat(request)
}

fn group(id: i32) -> KeyboardButtonRequestChat {
    KeyboardButtonRequestChat::new(id).chat_is_channel(false).bot_is_member(false)
}

fn channel(id: i32) -> KeyboardButtonRequestChat {
    KeyboardButtonRequestChat::new(id).chat_is_channel(true)
}

fn keyboard() -> ReplyKeyboardMarkup {
    let hide = || KeyboardButton::new(HIDE_KEYBOARD).style(ButtonStyle::Danger);
    let primary = ButtonStyle::Primary;
    ReplyKeyboardMarkup::new([
        vec![hide()],
        vec![
            users("USERs", KeyboardButtonRequestUsers::new(11).user_is_premium(false)).style(primary),
            users("PREMiUM USER", KeyboardButtonRequestUsers::new(12).user_is_premium(true)).style(primary),
            users("BOTs", KeyboardButtonRequestUsers::new(2).user_is_bot(true)).style(ButtonStyle::Success),
        ],
        vec![
            chat("👥 GROUP 👥", group(3).chat_is_created(false)),
            chat("🤼‍♀️ CHANNEL 🤼‍♂️", channel(4).chat_is_created(false)).style(primary),
        ],
        vec![chat(
            "List of Group Chats where I am an administrator",
            group(31).chat_is_created(false).user_administrator_rights(ChatPrivileges::new().can_manage_chat(true)),
        )],
        vec![
            chat(
                "List of Channels where I am an administrator",
                channel(32)
                    .chat_is_created(false)
                    .user_administrator_rights(ChatPrivileges::new().can_manage_chat(true).can_restrict_members(true)),
            )
            .style(primary),
        ],
        vec![
            chat("List of my Group Chats", group(41).chat_is_created(true)),
            chat("List of my Channels", channel(42).chat_is_created(true)).style(primary),
        ],
        vec![hide()],
    ])
    .placeholder(INFO_PLACEHOLDER)
    .resize(true)
    .one_time(true)
    .persistent(true)
    .selective(false)
}

pub async fn command(msg: Message) -> Result<()> {
    msg.reply(INFO_PROMPT).reply_markup(keyboard()).await?;
    Ok(())
}

/// Users shared from the keyboard: each one's name and a guess of when their account was made.
pub async fn users_shared(msg: Message) -> Result<()> {
    let Some(ServiceAction::UsersShared(shared)) = &msg.service else {
        return Ok(());
    };
    if shared.users.is_empty() {
        return Ok(());
    }
    let now = now();
    let text = shared
        .users
        .iter()
        .map(|u| texts::shared_user(u.user_id, u.first_name.as_deref(), u.last_name.as_deref(), now))
        .collect::<Vec<_>>()
        .join("\n");
    msg.reply(text).html().await?;
    Ok(())
}

pub async fn hide(msg: Message) -> Result<()> {
    msg.reply(KEYBOARD_GONE).reply_markup(ReplyKeyboardRemove::new()).await?;
    Ok(())
}
