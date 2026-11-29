//! tg BOT API (category 4, provider 16): the methods and types of the official Bot API page, searched by name.

use std::fmt::Write as _;

use super::{Ctx, Failure, MAX_RESULTS, Request, Response, Site, Step};
use crate::core::answer::{Answer, Article, Content, Post, Preview, escape};

const PAGE_URL: &str = "https://core.telegram.org/bots/api";
const PAGE_KEEP_SECS: u32 = 86_400;
const LIST_CHARS: usize = 150;
const POST_CHARS: usize = 3000;

pub struct BotApi;

pub static BOT_API: BotApi = BotApi;

impl Site for BotApi {
    fn start(&self, _ctx: &Ctx<'_>) -> Step {
        Step::Next { request: Request::get(PAGE_URL).keep(PAGE_KEEP_SECS), carry: String::new() }
    }

    fn step(&self, ctx: &Ctx<'_>, _carry: &str, response: &Response) -> Step {
        if let Some(failure) = bad_status(response.status) {
            return Step::Fail(failure);
        }
        match Docs::parse(&response.text()) {
            Some(docs) => Step::Done(docs.answer(ctx.query, ctx.offset)),
            None => Step::Fail(Failure::Changed),
        }
    }
}

/// The failure a non-success HTTP status stands for; None for 2xx.
pub(super) fn bad_status(status: u16) -> Option<Failure> {
    match status {
        200..=299 => None,
        429 => Some(Failure::RateLimited),
        401 | 403 => Some(Failure::Blocked),
        500..=599 => Some(Failure::Network),
        _ => Some(Failure::Changed),
    }
}

/// How well `name` matches `needle`, ignoring ASCII case: 0 exact, 1 prefix, 2 anywhere inside.
pub(super) fn rank(name: &str, needle: &str) -> Option<u8> {
    let (name, needle) = (name.as_bytes(), needle.as_bytes());
    if needle.is_empty() {
        None
    } else if name.eq_ignore_ascii_case(needle) {
        Some(0)
    } else if name.len() > needle.len() && name[..needle.len()].eq_ignore_ascii_case(needle) {
        Some(1)
    } else if name.windows(needle.len()).any(|window| window.eq_ignore_ascii_case(needle)) {
        Some(2)
    } else {
        None
    }
}

/// `text` cut to at most `max` characters, ending in `…` when it was cut.
pub(super) fn shorten(text: &str, max: usize) -> String {
    if text.char_indices().nth(max).is_none() {
        text.to_owned()
    } else {
        let keep = text.char_indices().nth(max.saturating_sub(1)).map_or(text.len(), |(at, _)| at);
        format!("{}…", text[..keep].trim_end())
    }
}

/// Decodes the HTML entities of `text`: the common named ones and numeric references.
pub(super) fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some((c, len)) = entity(rest) {
            out.push(c);
            rest = &rest[len..];
        } else {
            out.push('&');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

/// The character of the entity `text` starts with (`&amp;`), and the bytes it takes.
fn entity(text: &str) -> Option<(char, usize)> {
    let end = text.bytes().take(12).position(|b| b == b';')?;
    let name = &text[1..end];
    let c = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "bull" => '•',
        _ => {
            let digits = name.strip_prefix('#')?;
            let code = match digits.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => digits.parse().ok()?,
            };
            char::from_u32(code)?
        }
    };
    Some((c, end + 1))
}

/// The text of an HTML fragment: tags dropped, entities decoded, whitespace collapsed.
pub(super) fn plain(fragment: &str) -> String {
    let mut text = String::with_capacity(fragment.len());
    let mut rest = fragment;
    while let Some(open) = rest.find('<') {
        text.push_str(&rest[..open]);
        match rest[open..].find('>') {
            Some(close) => {
                if rest[open + 1..open + close].starts_with("br") {
                    text.push(' ');
                }
                rest = &rest[open + close + 1..];
            }
            None => rest = "",
        }
    }
    text.push_str(rest);
    unescape(&text).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One method or type of the page.
struct Item<'a> {
    name: &'a str,
    anchor: &'a str,
    /// The page from the item's heading up to its parameter table.
    body: &'a str,
}

impl Item<'_> {
    fn is_method(&self) -> bool {
        self.name.starts_with(|c: char| c.is_ascii_lowercase())
    }

    fn url(&self) -> String {
        format!("{PAGE_URL}#{}", self.anchor)
    }

    /// The paragraphs that introduce the item.
    fn paragraphs(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = self.body;
        while let Some(open) = rest.find("<p>") {
            rest = &rest[open + 3..];
            let Some(close) = rest.find("</p>") else { break };
            let text = plain(&rest[..close]);
            if !text.is_empty() {
                out.push(text);
            }
            rest = &rest[close + 4..];
        }
        out
    }

    fn article(&self) -> Article {
        let url = self.url();
        let paragraphs = self.paragraphs();
        let kind = if self.is_method() { "method" } else { "type" };
        let mut html = format!("<b><a href=\"{}\">{}</a></b>", escape(&url), escape(self.name));
        if !paragraphs.is_empty() {
            let quote = escape(&shorten(&paragraphs.join("\n"), POST_CHARS));
            let _ = write!(html, "\n<blockquote expandable>{quote}</blockquote>");
        }
        let post = Post::new(html).preview(Preview::Url(url.clone()));
        let article = Article::new(format!("botapi {kind} {}", self.anchor), self.name, Content::Text(post)).url(url);
        if paragraphs.is_empty() { article } else { article.description(shorten(&paragraphs.join(" "), LIST_CHARS)) }
    }
}

/// The page, indexed.
struct Docs<'a> {
    /// `Bot API 10.5 November 22, 2026`, or as much of it as the page shows.
    release: String,
    items: Vec<Item<'a>>,
}

impl<'a> Docs<'a> {
    fn parse(html: &'a str) -> Option<Docs<'a>> {
        let mut items = Vec::new();
        let mut rest = html;
        while let Some(at) = rest.find("<h4>") {
            rest = &rest[at + 4..];
            let end = rest.find("</h4>")?;
            let (heading, after) = (&rest[..end], &rest[end + 5..]);
            let section = &after[..after.find("<h4>").unwrap_or(after.len())];
            let body_end = ["<h3>", "<table"].iter().filter_map(|stop| section.find(stop)).min();
            rest = after;
            if let Some(item) = item(heading, &section[..body_end.unwrap_or(section.len())]) {
                items.push(item);
            }
        }
        if items.is_empty() {
            return None;
        }
        Some(Docs { release: release(html), items })
    }

    fn answer(&self, query: &str, offset: &str) -> Answer {
        let mut found: Vec<(u8, usize)> =
            self.items.iter().enumerate().filter_map(|(at, item)| Some((rank(item.name, query)?, at))).collect();
        found.sort_by_key(|&(tier, _)| tier);
        let from = offset.parse::<usize>().unwrap_or(0);
        let results = found.iter().skip(from).take(MAX_RESULTS).map(|&(_, at)| self.items[at].article()).collect();
        let next = from.saturating_add(MAX_RESULTS);
        Answer {
            results,
            button: Some(format!("{} Found {} results for '{query}'", self.release, found.len())),
            next_offset: (next < found.len()).then(|| next.to_string()),
        }
    }
}

/// The item a `<h4>` heading names, when it names a single word: `<a class="anchor" name="x"></a>name`.
fn item<'a>(heading: &'a str, body: &'a str) -> Option<Item<'a>> {
    let anchor_from = heading.find("name=\"")? + 6;
    let anchor = &heading[anchor_from..anchor_from + heading[anchor_from..].find('"')?];
    let name = heading.rsplit_once("</a>")?.1.trim();
    if anchor.is_empty() || name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    Some(Item { name, anchor, body })
}

/// `Bot API 10.5 November 22, 2026`: the first entry of the "Recent changes" section.
fn release(html: &str) -> String {
    latest(html).unwrap_or_else(|| "Bot API".to_owned())
}

fn latest(html: &str) -> Option<String> {
    let section = &html[html.find("name=\"recent-changes\"")?..];
    let heading = &section[section.find("<h4>")? + 4..];
    let end = heading.find("</h4>")?;
    let date = plain(&heading[..end]);
    let after = &heading[end + 5..];
    let version = &after[after.find("<strong>")? + 8..];
    let version = plain(&version[..version.find("</strong>")?]);
    Some(format!("{version} {date}"))
}
