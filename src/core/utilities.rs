//! The Utilities provider: offline text tools, one inline result each, in a fixed order.

use std::fmt::Write as _;
use std::net::{IpAddr, Ipv4Addr};

use serde::Deserialize;

use super::answer::{Answer, Article, Content, Post, Preview, escape};
use super::created;
use super::icons;
use super::providers::{Failure, Request, Response};
use super::screen::{Action, Button, Style};

const BUTTON: &str = "ഇതൊക്കെ എങ്ങനെ സ്പ്ലൈൻ ആക്കും? \nFeature inspired by WJClub";

const CHECK: &str = "<blockquote expandable>This bot can give you two different informations, \
<b>Tap the button below to know</b>:\n\n\n- <b>if used in a private chat / normal group</b>: <i>will be able to \
tell you how many messages has been sent / received in private chats / normal groups by the user who used me</i>\n\
- <b>if used in supergroups / channels</b>: <i>will be able to tell you how many messages have ever been sent in \
that chat</i>\n\n</blockquote><a href=\"https://github.com/LonamiWebs/Telethon/pull/1005\"><b>#CREDITS</b></a>";

const NOT_INLINE: &str = "This works only on messages sent through inline mode.";

const CREATION: &str = "📅 <b>Account creation date</b>\n\nIf you are reading this, you are probably a very pale \
nerd without any hobbies or friends as we are. You should consider to go outside and enjoy the sunlight in your \
whitish face, as it helps your body to generate the important vitamine D.\n\n<b>How it works</b>\nTo quote \
<a href=\"https://t.me/c/1014048870/61860\">@Superuser27</a>: <i>Interpolation on known registration dates of \
certain IDs</i>.\nThe bot just has a large list of Account's IDs and their associated (known) creation dates and \
compares your id against this list.\n\n<b>My account creation date is wrong</b>\nSure. That is why there is a \
\"Approximately\" in front of it cutie. It is just a guess and very often the IDs given out at a time differ very \
much from each other, resulting in a sheer data mess. So just consider the date as some sort of art.\n\n";
const LOADING: &str = "<i>⏳ Loading Please Wait</i>";

const COLOUR: &str = "my color <i>ᵃˢ ˢᵉᵉⁿ ᵇᵉᶠᵒʳᵉ ᵗʰᵉ </i><a href=\"https://t.me/telegram/249\"><i>ᴼᶜᵗᵒᵇᵉʳ ³¹, ²⁰²³ \
ᴬᶜᶜᵒᵘⁿᵗ ᶜᵒˡᵒʳˢ</i></a><i> ᵘᵖᵈᵃᵗᵉ</i> was";

/// Legacy name colours by `user_id % 7`: name, accent, background, swatch.
const COLOURS: [(&str, &str, &str, &str); 7] = [
    ("red", "#ff6c5c", "#e0453a", icons::COLOUR_RED),
    ("orange", "#faa357", "#db863b", icons::COLOUR_ORANGE),
    ("violet", "#b18cf7", "#8e6bd8", icons::COLOUR_VIOLET),
    ("green", "#7fd25c", "#5bb33b", icons::COLOUR_GREEN),
    ("cyan", "#5ccfe0", "#3aa9bd", icons::COLOUR_CYAN),
    ("blue", "#66a9f2", "#4588d4", icons::COLOUR_BLUE),
    ("pink", "#f67fa6", "#d65c85", icons::COLOUR_PINK),
];

const FILE_HEADER: &str = "<a href=\"https://github.com/dcdunkan/deno-tg-file-id/\">ᴬ ˢᶦᵐᵖˡᵉ ᴰᵉⁿᵒ ᵐᵒᵈᵘˡᵉ ᵗᵒ \
ᵈᵉᶜᵒᵈᵉ ᶠᶦˡᵉ_ᶦᵈ ᵃⁿᵈ ᶠᶦˡᵉ_ᵘⁿᶦᑫᵘᵉ_ᶦᵈ ᵒᶠ ᴮᵒᵗ ᴬᴾᴵ ᵘᵖᵈᵃᵗᵉˢ ᵗᵒ ᵍᵉᵗ ᵐᵒʳᵉ ᶦⁿᶠᵒʳᵐᵃᵗᶦᵒⁿ ᵒᶠ ᵀᵉˡᵉᵍʳᵃᵐ ᶠᶦˡᵉˢ</a>";
const FILE_ID_LANGUAGE: &str = "FILE_ID (dcdunkan/deno-tg-file-id)";
const FILE_UNIQUE_ID_LANGUAGE: &str = "FILE_UNIQUE_ID (dcdunkan/deno-tg-file-id)";

const FILE_TYPES: [&str; 26] = [
    "thumbnail",
    "profile_photo",
    "photo",
    "voice",
    "video",
    "document",
    "encrypted",
    "temp",
    "sticker",
    "audio",
    "animation",
    "encrypted_thumbnail",
    "wallpaper",
    "video_note",
    "secure_raw",
    "secure",
    "background",
    "document_as_file",
    "ringtone",
    "call_log",
    "photo_story",
    "video_story",
    "self_destructing_photo",
    "self_destructing_video",
    "self_destructing_video_note",
    "self_destructing_voice_note",
];
const UNIQUE_TYPES: [&str; 6] = ["web", "photo", "document", "secure", "encrypted", "temp"];
const FILE_REFERENCE_FLAG: u32 = 1 << 25;
const WEB_LOCATION_FLAG: u32 = 1 << 24;

const HEX: &[u8; 16] = b"0123456789abcdef";
const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// The sticker set with Telegram's animated emoji, which holds the coin.
pub const COIN_SET: &str = "AnimatedEmojies";

/// Morse audio: 8 kHz mono 8-bit PCM, a 500 Hz tone, 60 ms per unit (20 words per minute).
const MORSE_RATE: u32 = 8000;
const UNIT_SAMPLES: usize = 480;
const UNIT_MS: usize = 60;
/// One period of the tone, 16 samples at 8 kHz.
const SINE: [u8; 16] = [128, 165, 196, 217, 224, 217, 196, 165, 128, 91, 60, 39, 32, 39, 60, 91];
/// Samples over which a tone fades in and out, so it does not click.
const RAMP: i32 = 40;

const RATES_URL: &str = "https://api.frankfurter.dev/v2/rate";
const RATES_SITE: &str = "https://frankfurter.dev";
/// Seconds an exchange rate is reused for.
const RATES_KEEP: u32 = 600;
/// Words a conversion may hold between its amount and currencies.
const CONNECTORS: [&str; 6] = ["to", "in", "into", "as", "=", "->"];

const RECEIVED: &str = "<b>Received URL, <i>Please Wait</i></b>";

/// The random outcomes of one inline answer: coin side, dice and dart faces in `1..=6`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Roll {
    pub heads: bool,
    pub dice: u8,
    pub dart: u8,
}

/// The user who sent the inline query or chose the result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asker<'a> {
    pub id: i64,
    pub first_name: &'a str,
    pub last_name: Option<&'a str>,
}

/// What to do with an inline message after its result was chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Followup {
    /// Replace the text and remove the keyboard.
    Edit(Post),
    /// Replace the keyboard only.
    Keyboard(Vec<Vec<Button>>),
    /// Look the sticker set up, then edit with [`sticker_set_emoji`], [`sticker_set_owner`] or
    /// [`sticker_set_missing`].
    StickerSet { name: String, owner: bool },
    /// Show `caption` with the Morse code as audio ([`morse_wav`]) when it can be stored, else `caption` alone.
    Morse { caption: Post, audio: MorseAudio },
    /// Send [`rate_request`], then edit with [`converted`].
    Currency(Conversion),
    /// Follow the link's redirects, then edit with [`expanded`].
    Expand(String),
    /// Read the public channel post, then copy it into the message or edit with [`channel_post_failed`] or
    /// [`channel_post_missing`].
    ChannelPost(PostLink),
}

/// The audio file of a Morse code, as the original names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MorseAudio {
    pub code: String,
    pub file_name: String,
    pub title: String,
    pub performer: String,
}

/// A currency conversion: `amount` as typed (without thousands separators), ISO codes in uppercase.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conversion {
    pub amount: String,
    pub from: String,
    pub to: String,
}

/// A post of a public channel: `t.me/<channel>/<id>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PostLink {
    pub url: String,
    pub channel: String,
    pub id: i32,
}

/// Which set a coin, dice or dart sticker comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RollSet {
    /// [`COIN_SET`].
    Coin,
    /// Telegram's set for the 🎲 dice.
    Dice,
    /// Telegram's set for the 🎯 dice.
    Dart,
}

/// A sticker the original sends right before a coin, dice or dart result: the sticker in `set` whose emoji is
/// `emoji`, offered with the result id `id`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RollSticker {
    pub id: String,
    pub set: RollSet,
    pub emoji: String,
}

/// A Bot API inline message id, decoded; Telegram hands out either layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InlineId {
    /// 24-byte `inputBotInlineMessageID64`.
    Long { dc_id: i32, owner_id: i64, id: i32, access_hash: i64 },
    /// 20-byte `inputBotInlineMessageID`.
    Short { dc_id: i32, id: i64, access_hash: i64 },
}

impl InlineId {
    /// The first five little-endian 32-bit words of the encoded id.
    pub fn words(&self) -> [i32; 5] {
        match *self {
            InlineId::Long { dc_id, owner_id, id, access_hash } => {
                let (owner_low, owner_high) = halves(owner_id);
                [dc_id, owner_low, owner_high, id, halves(access_hash).0]
            }
            InlineId::Short { dc_id, id, access_hash } => {
                let (id_low, id_high) = halves(id);
                let (hash_low, hash_high) = halves(access_hash);
                [dc_id, id_low, id_high, hash_low, hash_high]
            }
        }
    }
}

/// The answer to a button press. `edit` Some replaces the text (with `rows` as its keyboard, or none); `edit`
/// None with `rows` Some replaces the keyboard only.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PressReply {
    pub toast: Option<String>,
    pub alert: bool,
    pub edit: Option<Post>,
    pub rows: Option<Vec<Vec<Button>>>,
}

/// A decoded Bot API `file_id`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileId {
    pub version: u8,
    pub sub_version: Option<u8>,
    pub dc_id: i32,
    pub kind: u32,
    pub file_reference: Option<Vec<u8>>,
    pub location: FileLocation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileLocation {
    Web { url: String, access_hash: i64 },
    Remote { id: i64, access_hash: i64 },
}

/// A decoded Bot API `file_unique_id`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileUniqueId {
    pub kind: u32,
    pub location: UniqueLocation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UniqueLocation {
    Web(String),
    Photo { volume_id: i64, local_id: i32 },
    Id(i64),
}

/// All Utilities results for `query`, in the original's order.
pub fn answer(query: &str, roll: Roll, asker: &Asker<'_>) -> Answer {
    let button = Some(BUTTON.to_string());
    if query.is_empty() {
        return Answer { button, ..Answer::default() };
    }
    let q = escape(query);
    let mut results = vec![
        article("turibotdcheck", "Get current Message ID", CHECK.to_string())
            .description(" Tap this to Send this message in your Saved Messages or a Channel ")
            .rows(wait("turibotdcheck")),
        coin(roll.heads),
        dice(roll.dice),
        dart(roll.dart),
    ];
    results.extend(text_tools(query, &q));
    results.extend(tools(query, &q));
    results.push(colour(asker.id));
    results.push(file_id_article(query, &q));
    results.push(file_unique_id_article(query, &q));
    Answer { results, button, next_offset: None }
}

/// What to do once the result `result_id` was chosen for `query`; None leaves the message as posted. `bot` is the
/// bot's username, which names the Morse audio.
pub fn chosen(result_id: &str, query: &str, asker: &Asker<'_>, bot: &str, now_unix: i64) -> Option<Followup> {
    let name = || query.trim().to_string();
    match result_id {
        "turibotdcheck" => Some(Followup::Keyboard(check_rows())),
        "mtusb_sticker_set_short_name" => Some(Followup::StickerSet { name: name(), owner: false }),
        "mtusb_sticker_set_239556789_heck" => Some(Followup::StickerSet { name: name(), owner: true }),
        "morsecode" => {
            let code = morse(query);
            let audio = MorseAudio {
                file_name: format!("@{bot}.wav"),
                title: format!("@{bot} {code}"),
                performer: format!("{query} @{bot}"),
                code,
            };
            Some(Followup::Morse { caption: morse_caption(query, &audio.code), audio })
        }
        "unshortlongurls" if is_url(query) => Some(Followup::Expand(name())),
        "unshortlongurls" => Some(Followup::Edit(expand_failed(query))),
        "moshanampublicstuff" => {
            Some(post_link(query).map_or_else(|| Followup::Edit(channel_post_usage()), Followup::ChannelPost))
        }
        "calculator" => Some(Followup::Edit(calculation(query))),
        "currency" => Some(conversion(query).map_or_else(|| Followup::Edit(invalid(query)), Followup::Currency)),
        "info_complete_TG" => Some(Followup::Edit(Post::new(format!("{CREATION}{}", you(asker, now_unix))))),
        _ => None,
    }
}

/// The sticker the original sends right before the result `article_id`: the coin before heads, the dice and dart
/// faces before their texts.
pub fn roll_sticker(article_id: &str) -> Option<RollSticker> {
    if article_id == "rand coni head" {
        return Some(RollSticker { id: "rand coin head".to_string(), set: RollSet::Coin, emoji: "🪙".to_string() });
    }
    let (prefix, set, face) = if let Some(face) = article_id.strip_prefix("roll dice ") {
        ("rand dice", RollSet::Dice, face)
    } else {
        ("rand dart", RollSet::Dart, article_id.strip_prefix("throw dart ")?)
    };
    let face: u8 = face.parse().ok().filter(|&face| face < 6)?;
    Some(RollSticker { id: format!("{prefix} {face}"), set, emoji: format!("{}\u{20e3}", face + 1) })
}

/// `<title>: <emoji> <emoji> …`, the title linking to the set.
pub fn sticker_set_emoji(name: &str, title: &str, emojis: &[String]) -> Post {
    Post::new(format!("{}: {}", set_link(name, title), escape(&emojis.join(" "))))
}

/// The set's creator: the high 32 bits of the set id, and that plus 2³² as the original shows it.
pub fn sticker_set_owner(name: &str, set_id: i64) -> Post {
    let owner = set_id >> 32;
    Post::new(format!("{}\n🆔 <code>{owner}</code>\n🚫 <code>{}</code>", set_link(name, name), owner + 4_294_967_296))
}

pub fn sticker_set_missing(name: &str) -> Post {
    Post::new(format!("Sticker set <code>{}</code> not found.", escape(name)))
}

pub fn morse_caption(text: &str, code: &str) -> Post {
    Post::new(format!("Morse Code of <b>{}</b>: <blockquote expandable>{}</blockquote>", escape(text), escape(code)))
}

/// A WAV file of `code` as [`morse`] writes it: a dot is one unit of tone, a dash three, with one unit of silence
/// between them, three between letters and seven between words.
pub fn morse_wav(code: &str) -> Vec<u8> {
    let marks = morse_marks(code);
    let samples: usize = marks.iter().map(|&(_, units)| units * UNIT_SAMPLES).sum();
    let data = u32::try_from(samples).unwrap_or(u32::MAX - 36);
    let mut wav = Vec::with_capacity(44 + samples);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&MORSE_RATE.to_le_bytes());
    wav.extend_from_slice(&MORSE_RATE.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&8_u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data.to_le_bytes());
    for (tone, units) in marks {
        let length = units * UNIT_SAMPLES;
        if !tone {
            wav.resize(wav.len() + length, 128);
            continue;
        }
        for at in 0..length {
            let fade = i32::try_from(at.min(length - 1 - at)).unwrap_or(RAMP).min(RAMP);
            let wave = i32::from(SINE[at % SINE.len()]) - 128;
            wav.push(u8::try_from(128 + wave * fade / RAMP).unwrap_or(128));
        }
    }
    wav
}

/// How long [`morse_wav`] plays, in whole seconds, at least one.
pub fn morse_seconds(code: &str) -> u32 {
    let units: usize = morse_marks(code).iter().map(|&(_, units)| units).sum();
    u32::try_from((units * UNIT_MS).div_ceil(1000)).unwrap_or(u32::MAX).max(1)
}

/// Tone (`true`) and silence lengths in units.
fn morse_marks(code: &str) -> Vec<(bool, usize)> {
    let mut marks = Vec::new();
    for (w, word) in code.split(" / ").enumerate() {
        if w > 0 {
            marks.push((false, 7));
        }
        for (l, letter) in word.split(' ').filter(|letter| !letter.is_empty()).enumerate() {
            if l > 0 {
                marks.push((false, 3));
            }
            for (s, symbol) in letter.chars().enumerate() {
                if s > 0 {
                    marks.push((false, 1));
                }
                marks.push((true, if symbol == '-' { 3 } else { 1 }));
            }
        }
    }
    marks
}

/// Whether the query is one web link, as the link expander takes it.
pub fn is_url(text: &str) -> bool {
    let text = text.trim();
    let rest = ["https://", "http://"].iter().find_map(|scheme| {
        text.get(..scheme.len()).filter(|head| head.eq_ignore_ascii_case(scheme)).map(|_| &text[scheme.len()..])
    });
    rest.is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/')) && !text.contains(char::is_whitespace)
}

/// Whether `host` (IPv6 in brackets, as in a URL) may be fetched for a user: not this machine or a private network.
pub fn public_host(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let local = [".localhost", ".local", ".internal", ".lan", ".home.arpa"];
    if host.is_empty() || host == "localhost" || local.iter().any(|suffix| host.ends_with(suffix)) {
        return false;
    }
    let bare = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')).unwrap_or(&host);
    match bare.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => public_v4(ip),
        Ok(IpAddr::V6(ip)) => {
            if let Some(mapped) = ip.to_ipv4_mapped() {
                public_v4(mapped)
            } else {
                let first = ip.segments()[0];
                !(ip.is_loopback() || ip.is_unspecified() || ip.is_multicast())
                    && first & 0xfe00 != 0xfc00
                    && first & 0xffc0 != 0xfe80
            }
        }
        Err(_) => !bare.bytes().all(|b| b.is_ascii_digit() || b == b'.'),
    }
}

fn public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        || a == 0
        || (a == 100 && b & 0xc0 == 64))
}

/// The edit after following `link`: where it leads (final status and URL), or why that failed. A link that ends in
/// an error page counts as expanded only when it was redirected somewhere else.
pub fn expanded(link: &str, result: Result<(u16, String), Failure>) -> Post {
    let Ok((status, target)) = result else {
        return expand_failed(link);
    };
    let moved = target.trim_end_matches('/') != link.trim().trim_end_matches('/');
    if !moved && status >= 400 {
        return expand_failed(link);
    }
    let head = if moved { "🔗 <b>Expanded</b>" } else { "🔗 <b>Not a short link</b>, it leads nowhere else:" };
    let html = format!("{head} <a href=\"{}\">link</a>\n\n{}", escape(link.trim()), escape(&target));
    Post::new(html).preview(Preview::Url(target))
}

/// The original's text when a link cannot be expanded.
pub fn expand_failed(link: &str) -> Post {
    Post::new(format!(
        "<b>Sorry, I couldn't expand that <a href=\"{}\">link</a>. It might be broken or offline.</b>",
        escape(link.trim())
    ))
}

/// A conversion like `100 usd to eur`, `usd eur` (one unit) or `USD in EUR 1,000`; None when it is not one.
pub fn conversion(query: &str) -> Option<Conversion> {
    let mut amount = None;
    let mut codes = Vec::with_capacity(2);
    for word in query.split_whitespace() {
        let lower = word.to_ascii_lowercase();
        if CONNECTORS.contains(&lower.as_str()) {
            continue;
        }
        if word.len() == 3 && word.bytes().all(|b| b.is_ascii_alphabetic()) {
            codes.push(word.to_ascii_uppercase());
            continue;
        }
        let number = word.replace(',', "");
        let value: f64 = number.parse().ok()?;
        if amount.is_some() || !value.is_finite() || value < 0.0 {
            return None;
        }
        amount = Some(number);
    }
    let [from, to] = <[String; 2]>::try_from(codes).ok()?;
    Some(Conversion { amount: amount.unwrap_or_else(|| "1".to_string()), from, to })
}

/// The rate request of `conversion`, from Frankfurter (free, no key).
pub fn rate_request(conversion: &Conversion) -> Request {
    let url = format!("{RATES_URL}/{}/{}", conversion.from, conversion.to);
    Request::get(url).header("accept", "application/json").keep(RATES_KEEP)
}

#[derive(Deserialize)]
struct Rate {
    rate: f64,
    date: String,
}

/// The edit after the rate request of `conversion` for `query` answered `response`, or failed.
pub fn converted(query: &str, conversion: &Conversion, response: Result<&Response, Failure>) -> Post {
    let failure = match response {
        Ok(response) if (200..300).contains(&response.status) => match serde_json::from_slice::<Rate>(&response.body) {
            Ok(rate) if rate.rate.is_finite() => return conversion_post(conversion, &rate),
            _ => Failure::Changed,
        },
        Ok(response) if matches!(response.status, 400 | 404 | 422) => return invalid(query),
        Ok(response) if response.status >= 500 => Failure::Network,
        Ok(_) => Failure::Changed,
        Err(failure) => failure,
    };
    Post::new(format!("⚠️ Could not convert <code>{}</code>: {}.", escape(query), failure.text()))
}

fn conversion_post(conversion: &Conversion, rate: &Rate) -> Post {
    let Conversion { amount, from, to } = conversion;
    let result = amount.parse::<f64>().unwrap_or_default() * rate.rate;
    Post::new(format!(
        "💱 <b>{} {from}</b> = <b>{} {to}</b>\n<i>1 {from} = {} {to}, rate of {}</i>\n\
         <a href=\"{RATES_SITE}\">Frankfurter</a>",
        escape(amount),
        money(result),
        rate.rate,
        escape(&rate.date)
    ))
}

/// Two decimals, or up to eight for amounts below one cent.
fn money(value: f64) -> String {
    if value.abs() >= 0.01 || value.abs() < f64::MIN_POSITIVE {
        return format!("{value:.2}");
    }
    let text = format!("{value:.8}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "0" || text == "-0" { format!("{value:.2e}") } else { text.to_string() }
}

/// The original's answer to anything that is not a conversion.
pub fn invalid(query: &str) -> Post {
    Post::new(format!("INvalid expreSSion <code>{}</code>", escape(query)))
}

/// A public channel post link: `[https://]t.me/[s/]<channel>/<id>`, also on `telegram.me` and `telegram.dog`.
pub fn post_link(text: &str) -> Option<PostLink> {
    let text = text.trim();
    let lower = text.to_ascii_lowercase();
    let start = ["https://", "http://"].iter().find_map(|scheme| lower.strip_prefix(scheme)).unwrap_or(&lower);
    let start = start.strip_prefix("www.").unwrap_or(start);
    let path = ["t.me/", "telegram.me/", "telegram.dog/"].iter().find_map(|host| start.strip_prefix(host))?;
    let path = &text[text.len() - path.len()..];
    let path = path.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/');
    let path = path.strip_prefix("s/").unwrap_or(path);
    let (channel, id) = path.split_once('/')?;
    let id: i32 = id.parse().ok().filter(|&id| id > 0)?;
    let valid = (4..=32).contains(&channel.len())
        && channel.starts_with(|c: char| c.is_ascii_alphabetic())
        && channel.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    valid.then(|| PostLink { url: format!("https://t.me/{channel}/{id}"), channel: channel.to_string(), id })
}

/// The edit when the query is not a public channel post link.
pub fn channel_post_usage() -> Post {
    Post::new(
        "<b>Send a public channel post link</b>, like <code>https://t.me/telegram/1</code>, to copy that post here. \
         Links to private channels (<code>t.me/c/…</code>) can't be read by a bot.",
    )
}

/// The edit when the post does not exist, was deleted or has nothing a bot can copy.
pub fn channel_post_missing(link: &PostLink) -> Post {
    Post::new(format!(
        "<b>Nothing to copy</b>: <a href=\"{}\">this post</a> doesn't exist, was deleted, or holds something a \
         message sent inline can't show (a sticker, poll, game or service message).",
        link.url
    ))
}

/// The edit when Telegram refused to give the bot the post, or to show it here; `error` is Telegram's error name.
pub fn channel_post_failed(link: &PostLink, error: &str) -> Post {
    let reason = match error {
        "CHANNEL_PRIVATE" => "The channel is private, or Telegram doesn't let a bot read a channel it hasn't joined.",
        "CHANNEL_INVALID" | "MSG_ID_INVALID" => "Telegram doesn't know that channel or post.",
        "USERNAME_NOT_OCCUPIED" | "USERNAME_INVALID" | "PEER_NOT_FOUND" => "No public channel has that username.",
        "CHAT_FORWARDS_RESTRICTED" => "The channel doesn't allow copying its posts.",
        "MEDIA_CAPTION_TOO_LONG" | "MESSAGE_TOO_LONG" => "The post is too long to show in this message.",
        "BOT_METHOD_INVALID" => "Telegram doesn't let bots read channel posts this way.",
        _ => "Telegram refused the request.",
    };
    Post::new(format!(
        "<b>Couldn't copy <a href=\"{}\">this post</a></b>: {reason}\n<i>Telegram said</i> <code>{}</code>",
        link.url,
        escape(error)
    ))
}

/// The reply to a press on a Utilities button; None when `data` is not one. `inline` is the pressed message's
/// inline message id, when it was sent through inline mode.
pub fn press(data: &str, inline: Option<&InlineId>) -> Option<PressReply> {
    if let Some(count) = counter(data, "pressf") {
        return Some(PressReply {
            rows: Some(wait_on(&format!("{count} Fs"), &format!("pressf#{count}"))),
            ..PressReply::default()
        });
    }
    if let Some(count) = counter(data, "oneclick") {
        return Some(PressReply {
            rows: Some(wait_on(&format!("{count} clicks"), &format!("oneclick#{count}"))),
            ..PressReply::default()
        });
    }
    match data {
        "turibotdcheck" | "turibotdcheck^show" | "turibotdcheck^edit" => Some(check_press(data, inline)),
        "mtusb_sticker_set_short_name"
        | "mtusb_sticker_set_239556789_heck"
        | "morsecode"
        | "unshortlongurls"
        | "moshanampublicstuff"
        | "calculator"
        | "currency"
        | "info_complete_TG" => Some(PressReply::default()),
        _ => None,
    }
}

/// Morse code of `text`: letters split by a space, words by ` / `; characters without a code are dropped.
pub fn morse(text: &str) -> String {
    let words: Vec<String> = text
        .split_whitespace()
        .map(|word| word.chars().filter_map(|c| morse_char(c.to_ascii_lowercase())).collect::<Vec<_>>().join(" "))
        .filter(|word| !word.is_empty())
        .collect();
    words.join(" / ")
}

/// Evaluates `+ - * / % ^`, parentheses, unary signs and decimals; None when malformed or not finite.
pub fn calculate(expression: &str) -> Option<String> {
    let mut calc = Calc { bytes: expression.as_bytes(), at: 0 };
    let value = calc.sum()?;
    if calc.peek().is_some() || !value.is_finite() {
        return None;
    }
    let value = if value.abs() < f64::MIN_POSITIVE { 0.0 } else { value };
    Some(value.to_string())
}

/// Decodes a hex string as the original: odd length is an error, any non-hex pair gives an empty value.
pub fn dehex(text: &str) -> String {
    if text.encode_utf16().count() % 2 == 1 {
        return "Invalid hexadecimal string: length must be even.".to_string();
    }
    let bytes: Option<Vec<u8>> =
        text.as_bytes().chunks(2).map(|pair| Some((nibble(pair[0])? << 4) | nibble(*pair.get(1)?)?)).collect();
    bytes.map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

pub fn to_hex(bytes: &[u8]) -> String {
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        hex.push(char::from(HEX[usize::from(byte >> 4)]));
        hex.push(char::from(HEX[usize::from(byte & 15)]));
    }
    hex
}

/// Standard base64 with `=` padding.
pub fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], chunk.get(1).copied().unwrap_or(0), chunk.get(2).copied().unwrap_or(0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(char::from(BASE64[usize::try_from((n >> shift) & 63).unwrap_or(0)]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Decodes base64 like JavaScript's `atob`: ASCII whitespace is ignored, padding is optional, leftover bits are
/// dropped. `url` takes the `-_` alphabet instead of `+/`.
pub fn base64_decode(text: &str, url: bool) -> Option<Vec<u8>> {
    let mut chars: Vec<u8> = text.bytes().filter(|&b| !matches!(b, b' ' | b'\t' | b'\n' | b'\x0c' | b'\r')).collect();
    if chars.len() % 4 == 0 {
        for _ in 0..2 {
            if chars.last() == Some(&b'=') {
                chars.pop();
            }
        }
    }
    if chars.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(chars.len() * 3 / 4);
    let (mut bits, mut held) = (0_u32, 0_u32);
    for c in chars {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' if !url => 62,
            b'/' if !url => 63,
            b'-' if url => 62,
            b'_' if url => 63,
            _ => return None,
        };
        bits = ((bits << 6) | u32::from(value)) & 0xFFFF;
        held += 6;
        if held >= 8 {
            held -= 8;
            out.push(u8::try_from((bits >> held) & 0xFF).unwrap_or(0));
        }
    }
    Some(out)
}

/// A `file_id` is base64url of zero run-length encoded bytes: type, dc, reference, id or url, hash, …, version.
pub fn decode_file_id(text: &str) -> Option<FileId> {
    let bytes = zero_decode(&base64_decode(text.trim(), true)?)?;
    let (&version, rest) = bytes.split_last()?;
    if !(2..=4).contains(&version) {
        return None;
    }
    let (sub_version, mut data) = if version == 4 {
        let (&sub, rest) = rest.split_last()?;
        (Some(sub), rest)
    } else {
        (None, rest)
    };
    let raw_kind = u32::from_le_bytes(take(&mut data)?);
    let dc_id = i32::from_le_bytes(take(&mut data)?);
    let file_reference = if raw_kind & FILE_REFERENCE_FLAG == 0 {
        None
    } else {
        let (reference, rest) = tl_bytes(data)?;
        data = rest;
        Some(reference.to_vec())
    };
    let location = if raw_kind & WEB_LOCATION_FLAG == 0 {
        let id = i64::from_le_bytes(take(&mut data)?);
        FileLocation::Remote { id, access_hash: i64::from_le_bytes(take(&mut data)?) }
    } else {
        let (url, rest) = tl_bytes(data)?;
        data = rest;
        let url = String::from_utf8_lossy(url).into_owned();
        FileLocation::Web { url, access_hash: i64::from_le_bytes(take(&mut data)?) }
    };
    let kind = raw_kind & !(FILE_REFERENCE_FLAG | WEB_LOCATION_FLAG);
    Some(FileId { version, sub_version, dc_id, kind, file_reference, location })
}

/// A `file_unique_id` is base64url of zero run-length encoded bytes: type, then a url, a photo location or an id.
pub fn decode_file_unique_id(text: &str) -> Option<FileUniqueId> {
    let bytes = zero_decode(&base64_decode(text.trim(), true)?)?;
    let mut data = bytes.as_slice();
    let kind = u32::from_le_bytes(take(&mut data)?);
    if usize::try_from(kind).ok()? >= UNIQUE_TYPES.len() {
        return None;
    }
    let location = if kind == 0 {
        UniqueLocation::Web(String::from_utf8_lossy(tl_bytes(data)?.0).into_owned())
    } else if data.len() == 12 {
        let volume_id = i64::from_le_bytes(take(&mut data)?);
        UniqueLocation::Photo { volume_id, local_id: i32::from_le_bytes(take(&mut data)?) }
    } else if data.len() == 8 {
        UniqueLocation::Id(i64::from_le_bytes(take(&mut data)?))
    } else {
        return None;
    };
    Some(FileUniqueId { kind, location })
}

fn article(id: &str, title: impl Into<String>, html: String) -> Article {
    Article::new(id, title, Content::Text(Post::new(html)))
}

fn plain(text: &str, data: &str) -> Button {
    Button { text: text.to_string(), style: Style::Plain, action: Action::Callback(data.to_string()) }
}

fn wait_on(text: &str, data: &str) -> Vec<Vec<Button>> {
    vec![vec![plain(text, data)]]
}

fn wait(data: &str) -> Vec<Vec<Button>> {
    wait_on("⏳", data)
}

fn coin(heads: bool) -> Article {
    let (id, title, html) = if heads {
        ("rand coni head", "Flip a Coin", "<code>🔥</code> <b>Heads</b>.")
    } else {
        ("rand coin tail", "🪙 Flip a Coin", "<code>❄️</code> <b>Tails</b>.")
    };
    article(id, title, html.to_string())
}

fn dice(face: u8) -> Article {
    let html = format!("<code>🎲</code>: <b>{face}</b>.");
    article(&format!("roll dice {}", face.saturating_sub(1)), "✨ Roll a Dice", html).thumb(icons::DICE)
}

fn dart(face: u8) -> Article {
    let html = format!("<code>🎯</code>: <b>{face}</b>.");
    article(&format!("throw dart {}", face.saturating_sub(1)), "🎯 Throw a Dart", html).thumb(icons::DART)
}

/// `<b>q</b>: <code>value</code>`; no code entity for an empty value.
fn pair(q: &str, value: &str) -> String {
    if value.is_empty() { format!("<b>{q}</b>: ") } else { format!("<b>{q}</b>: <code>{value}</code>") }
}

/// clappy, hex, Press F, one click, base64 and tiny text, in order.
fn text_tools(query: &str, q: &str) -> Vec<Article> {
    let mut tools = vec![
        article("clappy", "clappy mode for zac.cy", format!("<b>{}</b>", q.replace(' ', " 👏 ")))
            .description(format!(" {query} ")),
        article("tohext", "HEX converter", pair(q, &to_hex(query.as_bytes())))
            .description(format!(" bin2hex ( {query} ) ")),
        article("dehex", "HEX converter", pair(q, &escape(&dehex(query))))
            .description(format!(" hex2bin ( {query} ) ")),
        article("pressf", format!("Press F to {query}"), format!("<b>Press F to {q}</b>"))
            .description("   ")
            .rows(wait("pressf")),
        article("oneclick", format!("1 click = {query}"), format!("<b>1 click = {q}</b>"))
            .description("   ")
            .rows(wait("oneclick")),
    ];
    if let Some(bytes) = base64_decode(query, false) {
        tools.push(
            article("b64d", "base64 converter", pair(q, &escape(&String::from_utf8_lossy(&bytes))))
                .description(format!(" base64 DECODE ( {query} ) ")),
        );
    }
    tools.push(
        article("b64e", "base64 converter", pair(q, &base64_encode(query.as_bytes())))
            .description(format!(" base64 ENCODE ( {query} ) ")),
    );
    tools.push(tiny("tinytextsmall", query, small_caps));
    tools.push(tiny("tinytextsuper", query, superscript));
    tools.push(tiny("tinytextsub", query, subscript));
    tools
}

/// Sticker sets, code points, Morse, the link tools, calculator, currency and creation date, in order; the link
/// expander only for a link.
fn tools(query: &str, q: &str) -> Vec<Article> {
    let emoji = format!("✨ get the emojies in this sticker_set {query}");
    let creator = format!("☠️ find the creator of sticker set {query}");
    let mut tools = vec![
        article("mtusb_sticker_set_short_name", emoji, format!("<b>✨ get the emojies in this sticker_set {q}</b>"))
            .thumb(icons::STICKER_SET)
            .rows(wait("mtusb_sticker_set_short_name")),
        article("mtusb_sticker_set_239556789_heck", creator, format!("<b>☠️ find the creator of sticker set {q}</b>"))
            .thumb(icons::STICKER_SET)
            .rows(wait("mtusb_sticker_set_239556789_heck")),
        article(
            "JuanPotato UnicodeInfoBot",
            "Gives the codepoints of the characters in your message",
            format!(
                "<b>Gives the codepoints of the characters in your message</b> \n\
                 <blockquote expandable>{}</blockquote>",
                code_points(query)
            ),
        )
        .description(format!(" {query} ")),
        Article::new("morsecode", "Morse Code Generator", Content::Text(morse_caption(query, &morse(query))))
            .description(format!(" ▶️ {query} "))
            .thumb(icons::MORSE)
            .rows(wait("morsecode")),
    ];
    let link = is_url(query);
    let received = || {
        if link {
            Post::new(format!("<b>Received <a href=\"{q}\">URL</a>, <i>Please Wait</i></b>"))
                .preview(Preview::Url(query.trim().to_string()))
        } else {
            Post::new(RECEIVED)
        }
    };
    if link {
        tools.push(
            Article::new("unshortlongurls", " to unscramble links in no time", Content::Text(received()))
                .description(" Send me the link you want to unshort ")
                .rows(wait("unshortlongurls")),
        );
    }
    tools.push(
        Article::new("moshanampublicstuff", "Click Here to steal Public Channel stuffs", Content::Text(received()))
            .description(
                " With this update, we're helping theives to bring back the content that they want on Telegram and \
                 ensure that it…",
            )
            .thumb(icons::PUBLIC_STUFF)
            .rows(wait("moshanampublicstuff")),
    );
    tools.extend([
        article("calculator", format!("Calculate {query}"), format!("<b>Calculate {q}</b>")).rows(wait("calculator")),
        article("currency", format!("Convert {query}"), format!("<b>Convert {q}</b>")).rows(wait("currency")),
        article("info_complete_TG", "Guess your Telegram Creation Date", format!("{CREATION}{LOADING}"))
            .description(" inspired by @Superuser27 (Interpolation on known registration dates of certain IDs) ")
            .thumb(icons::CREATION_DATE)
            .rows(wait("info_complete_TG")),
    ]);
    tools
}

fn tiny(id: &str, query: &str, map: fn(char) -> char) -> Article {
    let text: String = query.chars().map(map).collect();
    let html = format!("<b>{}</b>", escape(&text));
    article(id, text, html).description(format!("  {query} "))
}

/// One escaped line per character: `U+0068 h`.
fn code_points(query: &str) -> String {
    let mut lines = String::new();
    let mut buf = [0; 4];
    for (i, c) in query.chars().enumerate() {
        if i > 0 {
            lines.push('\n');
        }
        let _ = write!(lines, "U+{:04X} {}", u32::from(c), escape(c.encode_utf8(&mut buf)));
    }
    lines
}

fn colour(user_id: i64) -> Article {
    let (name, accent, background, swatch) = COLOURS[usize::try_from(user_id.rem_euclid(7)).unwrap_or(0)];
    let html =
        format!("{COLOUR} <b>{name}</b>\n - accent: <code>{accent}</code>\n - background: <code>{background}</code>");
    article("whatsmycolorbot mendelmaleh tg_colorbot", format!(" {name}"), html)
        .description(format!(" your color is {name} "))
        .thumb(swatch)
}

fn file_id_article(query: &str, q: &str) -> Article {
    let body = decode_file_id(query).map_or_else(
        || format!("<b>error while decodeing TG File IDentifier</b> {}", pre(FILE_ID_LANGUAGE, q)),
        |file| pre(FILE_ID_LANGUAGE, &escape(&file_id_json(&file))),
    );
    article("dcdunkan FILE_ID", "Decode FILE_ID ", format!("{FILE_HEADER}\n\n{body}"))
        .description(format!("  {query} "))
        .thumb(icons::FILE_ID)
}

fn file_unique_id_article(query: &str, q: &str) -> Article {
    let html = decode_file_unique_id(query).map_or_else(
        || {
            format!(
                "{FILE_HEADER}\n\n \n\n<b>error while decodeing TG File UNIQUE IDentifier</b> {}",
                pre(FILE_UNIQUE_ID_LANGUAGE, q)
            )
        },
        |file| format!("{FILE_HEADER}\n\n{}", pre(FILE_UNIQUE_ID_LANGUAGE, &escape(&unique_json(&file)))),
    );
    article("dcdunkan FILE_UNIQUE_ID", "Decode FILE_UNIQUE_ID ", html)
        .description(format!("  {query} "))
        .thumb(icons::FILE_UNIQUE_ID)
}

fn pre(language: &str, html: &str) -> String {
    format!("<pre><code class=\"language-{language}\">{html}</code></pre>")
}

fn json_object(fields: &[String]) -> String {
    format!("{{\n  {}\n}}", fields.join(",\n  "))
}

fn file_id_json(file: &FileId) -> String {
    let mut fields = vec![format!("\"version\": {}", file.version)];
    if let Some(sub) = file.sub_version {
        fields.push(format!("\"sub_version\": {sub}"));
    }
    fields.push(format!("\"dc_id\": {}", file.dc_id));
    let kind = usize::try_from(file.kind).ok().and_then(|i| FILE_TYPES.get(i));
    fields.push(kind.map_or_else(|| format!("\"type\": {}", file.kind), |name| format!("\"type\": \"{name}\"")));
    if let Some(reference) = &file.file_reference {
        fields.push(format!("\"file_reference\": \"{}\"", to_hex(reference)));
    }
    match &file.location {
        FileLocation::Web { url, access_hash } => {
            fields.push(format!("\"url\": {}", json_string(url)));
            fields.push(format!("\"access_hash\": {access_hash}"));
        }
        FileLocation::Remote { id, access_hash } => {
            fields.push(format!("\"id\": {id}"));
            fields.push(format!("\"access_hash\": {access_hash}"));
        }
    }
    json_object(&fields)
}

fn unique_json(file: &FileUniqueId) -> String {
    let kind = usize::try_from(file.kind).ok().and_then(|i| UNIQUE_TYPES.get(i)).copied().unwrap_or_default();
    let mut fields = vec![format!("\"type\": \"{kind}\"")];
    match &file.location {
        UniqueLocation::Web(url) => fields.push(format!("\"url\": {}", json_string(url))),
        UniqueLocation::Photo { volume_id, local_id } => {
            fields.push(format!("\"volume_id\": {volume_id}"));
            fields.push(format!("\"local_id\": {local_id}"));
        }
        UniqueLocation::Id(id) => fields.push(format!("\"id\": {id}")),
    }
    json_object(&fields)
}

fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Expands each `0, n` pair into `n` zero bytes.
fn zero_decode(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(bytes.len() * 2);
    let mut iter = bytes.iter();
    while let Some(&byte) = iter.next() {
        if byte == 0 {
            out.resize(out.len() + usize::from(*iter.next()?), 0);
        } else {
            out.push(byte);
        }
    }
    Some(out)
}

fn take<const N: usize>(data: &mut &[u8]) -> Option<[u8; N]> {
    let (head, rest) = (*data).split_first_chunk::<N>()?;
    *data = rest;
    Some(*head)
}

/// A TL `bytes` field: its content and what follows its 4-byte padding.
fn tl_bytes(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let (len, head) = match *data.first()? {
        254 => {
            let [_, a, b, c] = *data.first_chunk::<4>()?;
            (usize::from(a) | (usize::from(b) << 8) | (usize::from(c) << 16), 4)
        }
        255 => return None,
        short => (usize::from(short), 1),
    };
    let content = data.get(head..head + len)?;
    let rest = data.get((head + len).next_multiple_of(4)..)?;
    Some((content, rest))
}

fn nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn counter(data: &str, name: &str) -> Option<u64> {
    let rest = data.strip_prefix(name)?;
    if rest.is_empty() {
        return Some(1);
    }
    Some(rest.strip_prefix('#')?.parse::<u64>().ok()?.saturating_add(1))
}

fn check_rows() -> Vec<Vec<Button>> {
    vec![vec![plain("show popup", "turibotdcheck^show"), plain("edit message", "turibotdcheck^edit")]]
}

fn check_press(data: &str, inline: Option<&InlineId>) -> PressReply {
    let Some(inline) = inline else {
        return PressReply { toast: Some(NOT_INLINE.to_string()), alert: true, ..PressReply::default() };
    };
    match data {
        "turibotdcheck^show" => {
            let w = inline.words();
            let popup = format!("1️⃣ {}\n2️⃣ {}\n3️⃣ {}\n4️⃣ {}\n5️⃣ {}", w[0], w[1], w[2], w[3], w[4]);
            PressReply { toast: Some(popup), alert: true, ..PressReply::default() }
        }
        "turibotdcheck^edit" => {
            let html = match *inline {
                InlineId::Long { dc_id, owner_id, id, .. } => format!(
                    "<b>DC ID</b>: <code>{dc_id}</code>\n<b>Chat ID</b>: <code>{owner_id}</code>\n\
                     <b>Message ID</b>: <code>{id}</code>"
                ),
                InlineId::Short { dc_id, id, .. } => {
                    format!("<b>DC ID</b>: <code>{dc_id}</code>\n<b>Packed ID</b>: <code>{id}</code>")
                }
            };
            PressReply { edit: Some(Post::new(html)), ..PressReply::default() }
        }
        _ => PressReply { rows: Some(check_rows()), ..PressReply::default() },
    }
}

/// The low and high 32-bit halves of `value`, as signed words.
fn halves(value: i64) -> (i32, i32) {
    let low = i32::try_from((value << 32) >> 32).unwrap_or_default();
    let high = i32::try_from(value >> 32).unwrap_or_default();
    (low, high)
}

fn set_link(name: &str, text: &str) -> String {
    format!("<a href=\"https://t.me/addstickers/{}\"><b>{}</b></a>", escape(name), escape(text))
}

/// The tail of the creation-date message once the asker is known.
fn you(asker: &Asker<'_>, now_unix: i64) -> String {
    let mut text = format!("👤 You\n ├ id: {}\n ├ first_name: {}\n", asker.id, escape(asker.first_name));
    if let Some(last_name) = asker.last_name {
        let _ = writeln!(text, " ├ last_name: {}", escape(last_name));
    }
    let _ = write!(text, " └ registered: {} {}", created::qualifier(asker.id), created::describe(asker.id, now_unix));
    text
}

fn calculation(query: &str) -> Post {
    let q = escape(query);
    Post::new(calculate(query).map_or_else(
        || format!("Failed to evaluate <code>{q}</code>"),
        |value| format!("🤖 <code>{q}</code> <b>=</b> {value}"),
    ))
}

/// A recursive-descent parser over the expression's bytes.
struct Calc<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Calc<'_> {
    fn peek(&mut self) -> Option<u8> {
        while self.bytes.get(self.at).is_some_and(u8::is_ascii_whitespace) {
            self.at += 1;
        }
        self.bytes.get(self.at).copied()
    }

    fn sum(&mut self) -> Option<f64> {
        let mut value = self.product()?;
        loop {
            match self.peek() {
                Some(b'+') => {
                    self.at += 1;
                    value += self.product()?;
                }
                Some(b'-') => {
                    self.at += 1;
                    value -= self.product()?;
                }
                _ => return Some(value),
            }
        }
    }

    fn product(&mut self) -> Option<f64> {
        let mut value = self.unary()?;
        loop {
            match self.peek() {
                Some(b'*') => {
                    self.at += 1;
                    value *= self.unary()?;
                }
                Some(b'/') => {
                    self.at += 1;
                    value /= self.unary()?;
                }
                Some(b'%') => {
                    self.at += 1;
                    value %= self.unary()?;
                }
                _ => return Some(value),
            }
        }
    }

    /// Signs bind looser than `^`, so `-2^2` is -4.
    fn unary(&mut self) -> Option<f64> {
        match self.peek() {
            Some(b'-') => {
                self.at += 1;
                Some(-self.unary()?)
            }
            Some(b'+') => {
                self.at += 1;
                self.unary()
            }
            _ => self.power(),
        }
    }

    /// Right-associative: `2^3^2` is 512.
    fn power(&mut self) -> Option<f64> {
        let base = self.atom()?;
        if self.peek() == Some(b'^') {
            self.at += 1;
            return Some(base.powf(self.unary()?));
        }
        Some(base)
    }

    fn atom(&mut self) -> Option<f64> {
        if self.peek()? == b'(' {
            self.at += 1;
            let value = self.sum()?;
            if self.peek()? != b')' {
                return None;
            }
            self.at += 1;
            return Some(value);
        }
        let start = self.at;
        while self.bytes.get(self.at).is_some_and(|b| b.is_ascii_digit() || *b == b'.') {
            self.at += 1;
        }
        std::str::from_utf8(&self.bytes[start..self.at]).ok()?.parse().ok()
    }
}

fn morse_char(c: char) -> Option<&'static str> {
    Some(match c {
        'a' => ".-",
        'b' => "-...",
        'c' => "-.-.",
        'd' => "-..",
        'e' => ".",
        'f' => "..-.",
        'g' => "--.",
        'h' => "....",
        'i' => "..",
        'j' => ".---",
        'k' => "-.-",
        'l' => ".-..",
        'm' => "--",
        'n' => "-.",
        'o' => "---",
        'p' => ".--.",
        'q' => "--.-",
        'r' => ".-.",
        's' => "...",
        't' => "-",
        'u' => "..-",
        'v' => "...-",
        'w' => ".--",
        'x' => "-..-",
        'y' => "-.--",
        'z' => "--..",
        '0' => "-----",
        '1' => ".----",
        '2' => "..---",
        '3' => "...--",
        '4' => "....-",
        '5' => ".....",
        '6' => "-....",
        '7' => "--...",
        '8' => "---..",
        '9' => "----.",
        '.' => ".-.-.-",
        ',' => "--..--",
        '?' => "..--..",
        '\'' => ".----.",
        '!' => "-.-.--",
        '/' => "-..-.",
        '(' => "-.--.",
        ')' => "-.--.-",
        '&' => ".-...",
        ';' => "-.-.-.",
        '-' => "-....-",
        '_' => "..--.-",
        '"' => ".-..-.",
        '$' => "...-..-",
        '@' => ".--.-.",
        _ => return None,
    })
}

fn small_caps(c: char) -> char {
    match c {
        'a' => 'ᴀ',
        'b' => 'ʙ',
        'c' => 'ᴄ',
        'd' => 'ᴅ',
        'e' => 'ᴇ',
        'f' => 'ꜰ',
        'g' => 'ɢ',
        'h' => 'ʜ',
        'i' => 'ɪ',
        'j' => 'ᴊ',
        'k' => 'ᴋ',
        'l' => 'ʟ',
        'm' => 'ᴍ',
        'n' => 'ɴ',
        'o' => 'ᴏ',
        'p' => 'ᴘ',
        'q' => 'ǫ',
        'r' => 'ʀ',
        't' => 'ᴛ',
        'u' => 'ᴜ',
        'v' => 'ᴠ',
        'w' => 'ᴡ',
        'y' => 'ʏ',
        'z' => 'ᴢ',
        _ => c,
    }
}

fn superscript(c: char) -> char {
    match c {
        'a' => 'ᵃ',
        'b' => 'ᵇ',
        'c' | 'C' => 'ᶜ',
        'd' => 'ᵈ',
        'e' => 'ᵉ',
        'f' | 'F' => 'ᶠ',
        'g' => 'ᵍ',
        'h' => 'ʰ',
        'i' => 'ᶦ',
        'j' => 'ʲ',
        'k' => 'ᵏ',
        'l' => 'ˡ',
        'm' => 'ᵐ',
        'n' => 'ⁿ',
        'o' => 'ᵒ',
        'p' => 'ᵖ',
        'q' | 'Q' => 'ᑫ',
        'r' => 'ʳ',
        's' | 'S' => 'ˢ',
        't' => 'ᵗ',
        'u' => 'ᵘ',
        'v' => 'ᵛ',
        'w' => 'ʷ',
        'x' | 'X' => 'ˣ',
        'y' | 'Y' => 'ʸ',
        'z' | 'Z' => 'ᶻ',
        'A' => 'ᴬ',
        'B' => 'ᴮ',
        'D' => 'ᴰ',
        'E' => 'ᴱ',
        'G' => 'ᴳ',
        'H' => 'ᴴ',
        'I' => 'ᴵ',
        'J' => 'ᴶ',
        'K' => 'ᴷ',
        'L' => 'ᴸ',
        'M' => 'ᴹ',
        'N' => 'ᴺ',
        'O' => 'ᴼ',
        'P' => 'ᴾ',
        'R' => 'ᴿ',
        'T' => 'ᵀ',
        'U' => 'ᵁ',
        'V' => 'ⱽ',
        'W' => 'ᵂ',
        '0' => '⁰',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        '4' => '⁴',
        '5' => '⁵',
        '6' => '⁶',
        '7' => '⁷',
        '8' => '⁸',
        '9' => '⁹',
        '+' => '⁺',
        '-' => '⁻',
        '=' => '⁼',
        '(' => '⁽',
        ')' => '⁾',
        _ => c,
    }
}

/// Letters of either case take the lowercase subscript when one exists.
fn subscript(c: char) -> char {
    match c.to_ascii_lowercase() {
        'a' => 'ₐ',
        'e' => 'ₑ',
        'h' => 'ₕ',
        'i' => 'ᵢ',
        'j' => 'ⱼ',
        'k' => 'ₖ',
        'l' => 'ₗ',
        'm' => 'ₘ',
        'n' => 'ₙ',
        'o' => 'ₒ',
        'p' => 'ₚ',
        'r' => 'ᵣ',
        's' => 'ₛ',
        't' => 'ₜ',
        'u' => 'ᵤ',
        'v' => 'ᵥ',
        'x' => 'ₓ',
        '0' => '₀',
        '1' => '₁',
        '2' => '₂',
        '3' => '₃',
        '4' => '₄',
        '5' => '₅',
        '6' => '₆',
        '7' => '₇',
        '8' => '₈',
        '9' => '₉',
        '+' => '₊',
        '-' => '₋',
        '=' => '₌',
        '(' => '₍',
        ')' => '₎',
        _ => c,
    }
}
