//! TG-API `DeeBUg` Tools: tells what a Telegram link is and what its parts are, without any request. Follows the link
//! formats of <https://core.telegram.org/api/links>.

use std::fmt::Write as _;

use super::{Ctx, Failure, Response, Site, Step, encode};
use crate::core::answer::{Answer, Article, Content, Post, escape};

const SUPPORTED: &str = "Send a t.me or tg:// link";
const VALUE_MAX: usize = 300;

pub struct Debug;

pub static DEBUG: Debug = Debug;

impl Site for Debug {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        Step::Done(answer(ctx.query))
    }

    fn step(&self, _ctx: &Ctx<'_>, _carry: &str, _response: &Response) -> Step {
        Step::Fail(Failure::Changed)
    }
}

/// The inspector's answer: one result describing the link, or none when the query is not a Telegram link.
pub fn answer(query: &str) -> Answer {
    let Some(info) = inspect(query) else {
        return Answer { button: Some(SUPPORTED.to_owned()), ..Answer::default() };
    };
    let summary = info.fields.first().map(|(_, value)| value.clone());
    let mut article = Article::new("debug_link", info.kind.clone(), Content::Text(Post::new(info.html())));
    if let Some(summary) = summary {
        article = article.description(summary);
    }
    Answer { results: vec![article], button: Some(SUPPORTED.to_owned()), next_offset: None }
}

struct Info {
    kind: String,
    fields: Vec<(String, String)>,
    web: Option<String>,
    tg: Option<String>,
}

impl Info {
    fn new(kind: impl Into<String>) -> Info {
        Info { kind: kind.into(), fields: Vec::new(), web: None, tg: None }
    }

    fn field(mut self, label: &str, value: impl Into<String>) -> Info {
        self.fields.push((label.to_owned(), value.into()));
        self
    }

    fn maybe(self, label: &str, value: Option<&str>) -> Info {
        match value {
            Some(value) => self.field(label, value),
            None => self,
        }
    }

    fn flag(self, label: &str, present: bool) -> Info {
        if present { self.field(label, "yes") } else { self }
    }

    fn links(mut self, web: String, tg: String) -> Info {
        self.web = Some(web).filter(|w| !w.is_empty());
        self.tg = Some(tg).filter(|t| !t.is_empty());
        self
    }

    fn html(&self) -> String {
        let mut out = format!("<b>{}</b>", escape(&self.kind));
        for (label, value) in &self.fields {
            let _ = write!(out, "\n<b>{}</b>: <code>{}</code>", escape(label), escape(&clip(value)));
        }
        if let Some(web) = &self.web {
            let _ = write!(out, "\n<b>t.me form</b>: <code>{}</code>", escape(&clip(web)));
        }
        if let Some(tg) = &self.tg {
            let _ = write!(out, "\n<b>tg:// form</b>: <code>{}</code>", escape(&clip(tg)));
        }
        out
    }
}

fn clip(value: &str) -> String {
    if value.chars().count() <= VALUE_MAX {
        return value.to_owned();
    }
    let head: String = value.chars().take(VALUE_MAX).collect();
    format!("{head}…")
}

struct Query(Vec<(String, String)>);

impl Query {
    fn parse(text: &str) -> Query {
        let pairs = text
            .split('&')
            .filter(|p| !p.is_empty())
            .map(|p| match p.split_once('=') {
                Some((k, v)) => (decode(k), decode(v)),
                None => (decode(p), String::new()),
            })
            .collect();
        Query(pairs)
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.0.iter().find(|(k, v)| k == key && !v.is_empty()).map(|(_, v)| v.as_str())
    }

    fn has(&self, key: &str) -> bool {
        self.0.iter().any(|(k, _)| k == key)
    }
}

/// Percent-decoding of one query component.
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
        {
            let pair = [bytes[i + 1], bytes[i + 2]];
            if let Some(byte) = std::str::from_utf8(&pair).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(byte);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `?a=b&flag` text of the pairs; a pair with an empty value is written as the bare key.
fn qs(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| if v.is_empty() { (*k).to_owned() } else { format!("{k}={}", encode(v)) })
        .collect::<Vec<_>>()
        .join("&")
}

fn with_query(base: &str, pairs: &[(&str, &str)]) -> String {
    if pairs.is_empty() { base.to_owned() } else { format!("{base}?{}", qs(pairs)) }
}

fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

fn username_ok(text: &str) -> bool {
    (5..=32).contains(&text.len())
        && text.starts_with(|c: char| c.is_ascii_alphabetic())
        && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn starts_with_ci(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len()).is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

fn inspect(query: &str) -> Option<Info> {
    let text = query.trim();
    if let Some(name) = text.strip_prefix('@') {
        return username_ok(name).then(|| profile(name, &Query(Vec::new())));
    }
    if starts_with_ci(text, "tg:") {
        let rest = text[3..].trim_start_matches('/');
        let rest = rest.split('#').next().unwrap_or_default();
        let (action, query) = rest.split_once('?').unwrap_or((rest, ""));
        let action = action.split('/').next().unwrap_or_default().to_ascii_lowercase();
        return (!action.is_empty()).then(|| tg_link(&action, &Query::parse(query)));
    }
    let mut rest = text;
    for scheme in ["https://", "http://"] {
        if starts_with_ci(rest, scheme) {
            rest = &rest[scheme.len()..];
            break;
        }
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = rest[..end].to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    if !["t.me", "telegram.me", "telegram.dog"].contains(&host) {
        return None;
    }
    let rest = rest[end..].split('#').next().unwrap_or_default();
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    web_link(&segments, &Query::parse(query))
}

fn web_link(segments: &[&str], q: &Query) -> Option<Info> {
    let first = *segments.first()?;
    let arg = segments.get(1).copied();
    if let Some(rest) = first.strip_prefix('+') {
        return (!rest.is_empty()).then(|| if digits(rest) { phone(rest) } else { invite(rest) });
    }
    if let Some(slug) = first.strip_prefix('$') {
        return (!slug.is_empty()).then(|| invoice(slug));
    }
    let lower = first.to_ascii_lowercase();
    let info = match (lower.as_str(), arg) {
        ("joinchat", Some(hash)) => invite(hash),
        ("addlist", Some(slug)) => folder(slug),
        ("addstickers", Some(set)) => sticker_set(set, false),
        ("addemoji", Some(set)) => sticker_set(set, true),
        ("addtheme", Some(slug)) => theme(slug),
        ("bg", Some(slug)) => wallpaper(Some(slug), q),
        ("invoice", Some(slug)) => invoice(slug),
        ("setlanguage", Some(lang)) => language(lang),
        ("login", Some(code)) => login(code),
        ("giftcode", Some(slug)) => gift_code(slug),
        ("m", Some(slug)) => business(slug),
        ("boost", Some(name)) => boost_of(Some(name), None),
        ("share" | "msg", Some("url")) | ("msg_url", _) => share(q),
        ("proxy" | "socks", _) => proxy(&lower, q),
        ("c", Some(channel)) if digits(channel) => {
            let (thread, post) = match (segments.get(2), segments.get(3)) {
                (Some(t), Some(p)) if digits(p) => (Some(*t), Some(*p)),
                (Some(p), _) => (None, Some(*p)),
                _ => (None, None),
            };
            private(channel, post.filter(|p| digits(p)), thread, q)
        }
        ("s", Some(_)) => return web_link(&segments[1..], q).map(|info| info.field("Web preview", "yes")),
        _ => return username_link(segments, q),
    };
    Some(info)
}

fn username_link(segments: &[&str], q: &Query) -> Option<Info> {
    let name = segments[0];
    if !username_ok(name) {
        return None;
    }
    let Some(second) = segments.get(1).copied() else {
        return Some(profile(name, q));
    };
    if second == "s" {
        if let Some(id) = segments.get(2).filter(|id| digits(id)) {
            return Some(story(name, id));
        }
        return None;
    }
    if let Some(id) = segments.get(2).filter(|id| digits(id)) {
        return Some(message(name, id, Some(second), q));
    }
    if digits(second) {
        return Some(message(name, second, None, q));
    }
    if second.len() >= 3 && second.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Some(mini_app(name, second, q));
    }
    None
}

fn tg_link(action: &str, q: &Query) -> Info {
    match action {
        "resolve" => {
            if let Some(number) = q.get("phone") {
                return phone(number);
            }
            let name = q.get("domain").unwrap_or_default();
            if let Some(id) = q.get("story") {
                return story(name, id);
            }
            if let Some(id) = q.get("post") {
                return message(name, id, None, q);
            }
            if let Some(app) = q.get("appname") {
                return mini_app(name, app, q);
            }
            profile(name, q)
        }
        "privatepost" => private(q.get("channel").unwrap_or_default(), q.get("post"), None, q),
        "join" => invite(q.get("invite").unwrap_or_default()),
        "addstickers" => sticker_set(q.get("set").unwrap_or_default(), false),
        "addemoji" => sticker_set(q.get("set").unwrap_or_default(), true),
        "addlist" => folder(q.get("slug").unwrap_or_default()),
        "addtheme" => theme(q.get("slug").unwrap_or_default()),
        "bg" => wallpaper(q.get("slug"), q),
        "msg" | "msg_url" | "share" => share(q),
        "proxy" | "socks" => proxy(action, q),
        "boost" => boost_of(q.get("domain"), q.get("channel")),
        "invoice" => invoice(q.get("slug").unwrap_or_default()),
        "setlanguage" => language(q.get("lang").unwrap_or_default()),
        "login" => Info::new("Login code link")
            .maybe("Code", q.get("code"))
            .maybe("Token", q.get("token"))
            .links(String::new(), with_query("tg://login", &pairs_of(q))),
        "confirmphone" => Info::new("Phone confirmation")
            .maybe("Phone", q.get("phone"))
            .maybe("Hash", q.get("hash"))
            .links(String::new(), with_query("tg://confirmphone", &pairs_of(q))),
        "giftcode" => gift_code(q.get("slug").unwrap_or_default()),
        "user" => {
            let id = q.get("id").unwrap_or_default();
            Info::new("User by id").field("User id", id).links(String::new(), format!("tg://user?id={}", encode(id)))
        }
        "openmessage" => Info::new("Message by id")
            .maybe("User id", q.get("user_id"))
            .maybe("Chat id", q.get("chat_id"))
            .maybe("Message id", q.get("message_id"))
            .links(String::new(), with_query("tg://openmessage", &pairs_of(q))),
        _ => {
            let mut info = Info::new(format!("tg://{action} link"));
            for (key, value) in &q.0 {
                info = info.field(key, value.as_str());
            }
            info.links(String::new(), with_query(&format!("tg://{action}"), &pairs_of(q)))
        }
    }
}

fn pairs_of(q: &Query) -> Vec<(&str, &str)> {
    q.0.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect()
}

const PROFILE_KEYS: [&str; 6] = ["start", "startgroup", "startapp", "startattach", "game", "admin"];

fn profile(name: &str, q: &Query) -> Info {
    let kind = if q.has("boost") {
        "Boost link"
    } else if q.has("start") {
        "Bot start link"
    } else if q.has("startgroup") {
        "Add bot to group link"
    } else if q.has("startapp") {
        "Mini App link"
    } else if q.has("startattach") {
        "Attachment menu link"
    } else if q.has("game") {
        "Game link"
    } else if q.has("admin") {
        "Add as admin link"
    } else if name.to_ascii_lowercase().ends_with("bot") {
        "Bot username"
    } else {
        "Public username"
    };
    let mut info = Info::new(kind).field("Username", format!("@{name}"));
    let mut pairs: Vec<(&str, &str)> = Vec::new();
    for key in PROFILE_KEYS {
        if q.has(key) {
            let value = q.get(key).unwrap_or_default();
            let label = match key {
                "start" => "Start parameter",
                "startgroup" => "Group start parameter",
                "startapp" => "Mini App parameter",
                "startattach" => "Attachment parameter",
                "game" => "Game short name",
                _ => "Admin rights",
            };
            info = if value.is_empty() { info.field(label, "(empty)") } else { info.field(label, value) };
            pairs.push((key, value));
        }
    }
    let mut tg_pairs = vec![("domain", name)];
    tg_pairs.extend(pairs.iter().copied());
    if q.has("boost") {
        return info.links(format!("https://t.me/{name}?boost"), format!("tg://boost?domain={}", encode(name)));
    }
    info.links(with_query(&format!("https://t.me/{name}"), &pairs), with_query("tg://resolve", &tg_pairs))
}

fn message(name: &str, id: &str, topic: Option<&str>, q: &Query) -> Info {
    let thread = topic.or_else(|| q.get("thread"));
    let kind = if topic.is_some() { "Message in a forum topic" } else { "Message link" };
    let info = Info::new(kind)
        .field("Username", format!("@{name}"))
        .field("Message id", id)
        .maybe("Thread", thread)
        .maybe("Comment (message in the discussion group)", q.get("comment"))
        .flag("Single message of an album", q.has("single"))
        .maybe("Timestamp", q.get("t"));
    let extras = extras(q, topic.is_some());
    let mut tg_pairs = vec![("domain", name), ("post", id)];
    if let Some(thread) = thread {
        tg_pairs.push(("thread", thread));
    }
    tg_pairs.extend(extras.iter().filter(|(k, _)| *k != "thread").copied());
    let path = match topic {
        Some(topic) => format!("https://t.me/{name}/{topic}/{id}"),
        None => format!("https://t.me/{name}/{id}"),
    };
    info.links(with_query(&path, &extras), with_query("tg://resolve", &tg_pairs))
}

/// The `thread`, `comment`, `single` and `t` parameters present in the query, in link order.
fn extras(q: &Query, skip_thread: bool) -> Vec<(&'static str, &str)> {
    ["thread", "comment", "single", "t"]
        .into_iter()
        .filter(|key| q.has(key) && !(skip_thread && *key == "thread"))
        .map(|key| (key, q.get(key).unwrap_or_default()))
        .collect()
}

fn private(channel: &str, post: Option<&str>, topic: Option<&str>, q: &Query) -> Info {
    let kind = if post.is_some() { "Private channel or group message" } else { "Private channel or group" };
    let thread = topic.or_else(|| q.get("thread"));
    let info = Info::new(kind)
        .field("Channel id", channel)
        .field("Bot API chat id", format!("-100{channel}"))
        .maybe("Message id", post)
        .maybe("Thread", thread)
        .maybe("Comment (message in the discussion group)", q.get("comment"))
        .flag("Single message of an album", q.has("single"))
        .maybe("Timestamp", q.get("t"));
    if q.has("boost") {
        return info
            .links(format!("https://t.me/c/{channel}?boost"), format!("tg://boost?channel={}", encode(channel)));
    }
    let extras = extras(q, topic.is_some());
    let mut web = format!("https://t.me/c/{channel}");
    if let Some(post) = post {
        if let Some(topic) = topic {
            let _ = write!(web, "/{topic}");
        }
        let _ = write!(web, "/{post}");
    }
    let mut tg_pairs = vec![("channel", channel)];
    if let Some(post) = post {
        tg_pairs.push(("post", post));
    }
    if let Some(thread) = thread {
        tg_pairs.push(("thread", thread));
    }
    tg_pairs.extend(extras.iter().filter(|(k, _)| *k != "thread").copied());
    info.links(with_query(&web, &extras), with_query("tg://privatepost", &tg_pairs))
}

fn story(name: &str, id: &str) -> Info {
    Info::new("Story link").field("Username", format!("@{name}")).field("Story id", id).links(
        format!("https://t.me/{name}/s/{id}"),
        format!("tg://resolve?domain={}&story={}", encode(name), encode(id)),
    )
}

fn mini_app(bot: &str, short_name: &str, q: &Query) -> Info {
    let param = q.get("startapp");
    let mut web_pairs = Vec::new();
    let mut tg_pairs = vec![("domain", bot), ("appname", short_name)];
    if q.has("startapp") {
        web_pairs.push(("startapp", param.unwrap_or_default()));
        tg_pairs.push(("startapp", param.unwrap_or_default()));
    }
    let info = Info::new("Direct Mini App link")
        .field("Bot", format!("@{bot}"))
        .field("App short name", short_name)
        .maybe("Mini App parameter", param);
    info.links(
        with_query(&format!("https://t.me/{bot}/{short_name}"), &web_pairs),
        with_query("tg://resolve", &tg_pairs),
    )
}

fn invite(hash: &str) -> Info {
    Info::new("Chat invite link")
        .field("Invite hash", hash)
        .links(format!("https://t.me/+{hash}"), format!("tg://join?invite={}", encode(hash)))
}

fn phone(number: &str) -> Info {
    let number = number.trim_start_matches('+');
    Info::new("Phone number link")
        .field("Phone", format!("+{number}"))
        .links(format!("https://t.me/+{number}"), format!("tg://resolve?phone={}", encode(number)))
}

fn folder(slug: &str) -> Info {
    Info::new("Chat folder invite")
        .field("Folder slug", slug)
        .links(format!("https://t.me/addlist/{slug}"), format!("tg://addlist?slug={}", encode(slug)))
}

fn sticker_set(name: &str, emoji: bool) -> Info {
    let (kind, web, tg) = if emoji {
        ("Custom emoji set", "addemoji", "tg://addemoji")
    } else {
        ("Sticker set", "addstickers", "tg://addstickers")
    };
    Info::new(kind)
        .field("Set name", name)
        .links(format!("https://t.me/{web}/{name}"), format!("{tg}?set={}", encode(name)))
}

fn theme(slug: &str) -> Info {
    Info::new("Theme link")
        .field("Theme slug", slug)
        .links(format!("https://t.me/addtheme/{slug}"), format!("tg://addtheme?slug={}", encode(slug)))
}

fn wallpaper(slug: Option<&str>, q: &Query) -> Info {
    let color = slug.filter(|s| s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit())).or_else(|| q.get("color"));
    let slug = slug.filter(|s| Some(*s) != color);
    let info = Info::new("Wallpaper link")
        .maybe("Wallpaper slug", slug)
        .maybe("Solid colour", color)
        .maybe("Mode", q.get("mode"))
        .maybe("Intensity", q.get("intensity"))
        .maybe("Background colour", q.get("bg_color"))
        .maybe("Rotation", q.get("rotation"));
    let mut tg_pairs: Vec<(&str, &str)> = Vec::new();
    if let Some(slug) = slug {
        tg_pairs.push(("slug", slug));
    }
    if let Some(color) = color {
        tg_pairs.push(("color", color));
    }
    let extra: Vec<(&str, &str)> =
        ["mode", "intensity", "bg_color", "rotation"].into_iter().filter_map(|k| q.get(k).map(|v| (k, v))).collect();
    tg_pairs.extend(extra.iter().copied());
    let id = slug.or(color).unwrap_or_default();
    info.links(with_query(&format!("https://t.me/bg/{id}"), &extra), with_query("tg://bg", &tg_pairs))
}

fn share(q: &Query) -> Info {
    let mut pairs = vec![("url", q.get("url").unwrap_or_default())];
    if let Some(text) = q.get("text") {
        pairs.push(("text", text));
    }
    Info::new("Share link")
        .maybe("URL to share", q.get("url"))
        .maybe("Text", q.get("text"))
        .links(with_query("https://t.me/share/url", &pairs), with_query("tg://msg_url", &pairs))
}

fn proxy(kind: &str, q: &Query) -> Info {
    let socks = kind == "socks";
    let keys: &[&str] = if socks { &["server", "port", "user", "pass"] } else { &["server", "port", "secret"] };
    let pairs: Vec<(&str, &str)> = keys.iter().filter_map(|k| q.get(k).map(|v| (*k, v))).collect();
    let info = Info::new(if socks { "SOCKS5 proxy link" } else { "MTProxy link" })
        .maybe("Server", q.get("server"))
        .maybe("Port", q.get("port"))
        .maybe("Secret", q.get("secret"))
        .maybe("Username", q.get("user"))
        .maybe("Password", q.get("pass"));
    info.links(with_query(&format!("https://t.me/{kind}"), &pairs), with_query(&format!("tg://{kind}"), &pairs))
}

fn boost_of(name: Option<&str>, channel: Option<&str>) -> Info {
    let info = Info::new("Boost link")
        .maybe("Username", name.map(|n| format!("@{n}")).as_deref())
        .maybe("Channel id", channel);
    match (name, channel) {
        (Some(name), _) => {
            info.links(format!("https://t.me/{name}?boost"), format!("tg://boost?domain={}", encode(name)))
        }
        (None, Some(id)) => {
            info.links(format!("https://t.me/c/{id}?boost"), format!("tg://boost?channel={}", encode(id)))
        }
        (None, None) => info,
    }
}

fn invoice(slug: &str) -> Info {
    Info::new("Invoice link")
        .field("Invoice slug", slug)
        .links(format!("https://t.me/invoice/{slug}"), format!("tg://invoice?slug={}", encode(slug)))
}

fn language(code: &str) -> Info {
    Info::new("Language pack link")
        .field("Language", code)
        .links(format!("https://t.me/setlanguage/{code}"), format!("tg://setlanguage?lang={}", encode(code)))
}

fn login(code: &str) -> Info {
    Info::new("Login code link")
        .field("Code", code)
        .links(format!("https://t.me/login/{code}"), format!("tg://login?code={}", encode(code)))
}

fn gift_code(slug: &str) -> Info {
    Info::new("Premium gift code")
        .field("Gift slug", slug)
        .links(format!("https://t.me/giftcode/{slug}"), format!("tg://giftcode?slug={}", encode(slug)))
}

fn business(slug: &str) -> Info {
    Info::new("Business chat link").field("Link slug", slug).links(format!("https://t.me/m/{slug}"), String::new())
}
