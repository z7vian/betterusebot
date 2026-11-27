//! Files the bot makes itself, such as Morse audio and generated images, become files stored on Telegram by being
//! sent once: to the private storage channel `STORAGE_CHAT_ID` when one is set, else to the user's own chat with the
//! bot, where the copy is deleted again. A message sent through inline mode can only be edited to a stored file,
//! never to a new upload.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use vaegram::prelude::*;
use vaegram::types::{Audio, Document, InlineMessageId, Media, Photo, Upload};

use crate::State;
use crate::core::answer::Post;
use crate::telegram;

/// Most stored files remembered; past this they are all forgotten at once.
const MAX_KEPT: usize = 256;

/// Files stored in this run, by a hash of their bytes, name and kind.
static STORED: LazyLock<Mutex<HashMap<u64, Stored>>> = LazyLock::new(Mutex::default);

/// How a file is sent for storing.
#[derive(Clone, Copy, Debug, Hash)]
pub enum Kind<'a> {
    Photo,
    Audio { title: &'a str, performer: &'a str, seconds: u32 },
}

/// A file Telegram stores.
#[derive(Clone, Debug)]
pub enum Stored {
    Photo(Photo),
    Audio(Audio),
    Document(Document),
}

impl Stored {
    /// The stored file as the media of an edit.
    pub fn media(&self) -> InputMedia<'_> {
        match self {
            Stored::Photo(photo) => InputMedia::photo(photo),
            Stored::Audio(audio) => InputMedia::audio(audio),
            Stored::Document(document) => InputMedia::document(document),
        }
    }
}

/// Stores `data` as `kind` under the file name `name`, or reuses the file stored for the same bytes, name and kind
/// earlier in this run. Without a storage channel the file goes to `user`'s chat with the bot and is deleted there
/// once stored. `None` when the upload failed (for example, the user never started the bot), which is logged.
pub async fn upload(
    state: &State,
    client: &Client,
    user: i64,
    data: &[u8],
    name: &str,
    kind: Kind<'_>,
) -> Option<Stored> {
    let channel = state.config.storage_chat();
    let chat = channel.unwrap_or(user);
    let key = {
        let mut hasher = DefaultHasher::new();
        (data, name, kind).hash(&mut hasher);
        hasher.finish()
    };
    if let Some(stored) = kept().get(&key) {
        return Some(stored.clone());
    }
    let file = Upload::bytes(name, data);
    let sent = match kind {
        Kind::Photo => client.send_photo(chat, file).await,
        Kind::Audio { title, performer, seconds } => {
            let seconds = i32::try_from(seconds).unwrap_or(i32::MAX);
            client.send_audio(chat, file).title(title).performer(performer).duration(seconds).await
        }
    };
    let message = match sent {
        Ok(message) => message,
        Err(e) => {
            eprintln!("storage: could not store {name}: {e}");
            return None;
        }
    };
    if channel.is_none() {
        if let Err(e) = client.delete_messages(chat, &[message.id]).await {
            eprintln!("storage: could not delete the stored copy of {name}: {e}");
        }
    }
    let stored = match message.media {
        Some(Media::Photo(photo)) => Stored::Photo(photo),
        Some(Media::Audio(audio)) => Stored::Audio(audio),
        Some(Media::Document(document)) => Stored::Document(document),
        _ => {
            eprintln!("storage: {name} came back without its file");
            return None;
        }
    };
    let mut kept = kept();
    if kept.len() >= MAX_KEPT {
        kept.clear();
    }
    kept.insert(key, stored.clone());
    Some(stored)
}

/// Turns a message sent through inline mode into `stored`, with `caption` under it and no keyboard.
pub async fn show(client: &Client, id: InlineMessageId, stored: &Stored, caption: &Post) -> Result<()> {
    telegram::unchanged(client.edit_inline_media(id, stored.media().caption(caption.html.as_str()).html()).await)
}

fn kept() -> MutexGuard<'static, HashMap<u64, Stored>> {
    STORED.lock().unwrap_or_else(PoisonError::into_inner)
}
