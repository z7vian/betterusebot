//! Emojipedia (category 5, provider 52): emoji found by name or keyword in an embedded Unicode table, each with its
//! code points and a link to its Emojipedia page. The site forbids bots, so nothing is fetched.

use super::{Ctx, Failure, MAX_RESULTS, Response, Site, Step};
use crate::core::answer::{Answer, Article, Content, Post, Preview, escape};

/// One emoji per line, tab-separated: emoji, name, keywords separated by `|`. Lines starting with `#` are the notice.
const DATA: &str = include_str!("data/emoji.tsv");
const PAGE: &str = "https://emojipedia.org/";
const BUTTON_QUERY_CHARS: usize = 30;
const VARIATION_SELECTOR: char = '\u{fe0f}';

pub static EMOJIPEDIA: Emojipedia = Emojipedia;

pub struct Emojipedia;

struct Entry {
    emoji: &'static str,
    name: &'static str,
    keywords: &'static str,
}

impl Site for Emojipedia {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let offset = ctx.offset.parse().unwrap_or(0);
        Step::Done(search(ctx.query, offset))
    }

    fn step(&self, _ctx: &Ctx<'_>, _carry: &str, _response: &Response) -> Step {
        Step::Fail(Failure::Changed)
    }
}

fn entries() -> impl Iterator<Item = Entry> {
    DATA.lines().filter(|line| !line.is_empty() && !line.starts_with('#')).filter_map(|line| {
        let mut columns = line.splitn(3, '\t');
        Some(Entry { emoji: columns.next()?, name: columns.next()?, keywords: columns.next().unwrap_or("") })
    })
}

/// One page of the emoji matching `query`, starting at match number `offset`.
pub fn search(query: &str, offset: usize) -> Answer {
    let needle = query.to_lowercase();
    let tokens: Vec<&str> = needle.split_whitespace().collect();
    let pictograph = needle.chars().any(is_pictograph);

    let mut found: Vec<(u8, usize, usize, Entry)> = entries()
        .enumerate()
        .filter_map(|(index, entry)| {
            let rank =
                if pictograph { same_emoji(entry.emoji, &needle).then_some(0) } else { tier(&entry, &needle, &tokens) };
            Some((rank?, entry.name.len(), index, entry))
        })
        .collect();
    found.sort_unstable_by_key(|m| (m.0, m.1, m.2));

    let total = found.len();
    let results =
        found.into_iter().skip(offset).take(MAX_RESULTS).map(|(_, _, index, entry)| article(index, &entry)).collect();
    let next = offset.saturating_add(MAX_RESULTS);
    let shown: String = query.chars().take(BUTTON_QUERY_CHARS).collect();
    Answer {
        results,
        button: Some(format!("Found {total} results for '{shown}'")),
        next_offset: (next < total).then(|| next.to_string()),
    }
}

fn article(index: usize, entry: &Entry) -> Article {
    let url = format!("{PAGE}{}", slug(entry.name));
    let html = format!(
        "{} <b>{}</b>\nCode points: {}\n<a href=\"{}\">Emojipedia</a>",
        escape(entry.emoji),
        escape(entry.name),
        code_points(entry.emoji),
        escape(&url)
    );
    let post = Post::new(html).preview(Preview::Url(url.clone()));
    let article =
        Article::new(index.to_string(), format!("{} {}", entry.emoji, entry.name), Content::Text(post)).url(url);
    if entry.keywords.is_empty() { article } else { article.description(entry.keywords.replace('|', ", ")) }
}

/// How well `entry` fits the lowercase `query`; lower is better, `None` is no match.
fn tier(entry: &Entry, query: &str, tokens: &[&str]) -> Option<u8> {
    let keywords = || entry.keywords.split('|');
    if entry.name.eq_ignore_ascii_case(query) {
        Some(1)
    } else if entry.name.split(|c: char| !c.is_alphanumeric()).any(|word| word.eq_ignore_ascii_case(query)) {
        Some(2)
    } else if keywords().any(|k| k.eq_ignore_ascii_case(query)) {
        Some(3)
    } else if word_prefix(entry.name, query) {
        Some(4)
    } else if contains(entry.name, query) {
        Some(5)
    } else if keywords().any(|k| starts_with(k, query)) {
        Some(6)
    } else if tokens.len() > 1
        && tokens.iter().all(|t| word_prefix(entry.name, t) || keywords().any(|k| starts_with(k, t)))
    {
        Some(7)
    } else {
        None
    }
}

fn contains(haystack: &str, needle: &str) -> bool {
    let (h, n) = (haystack.as_bytes(), needle.as_bytes());
    !n.is_empty() && h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
}

fn starts_with(haystack: &str, needle: &str) -> bool {
    let (h, n) = (haystack.as_bytes(), needle.as_bytes());
    !n.is_empty() && h.len() >= n.len() && h[..n.len()].eq_ignore_ascii_case(n)
}

/// `needle` occurs in `haystack` at the start of a word.
fn word_prefix(haystack: &str, needle: &str) -> bool {
    let (h, n) = (haystack.as_bytes(), needle.as_bytes());
    !n.is_empty()
        && h.windows(n.len())
            .enumerate()
            .any(|(i, w)| w.eq_ignore_ascii_case(n) && (i == 0 || !h[i - 1].is_ascii_alphanumeric()))
}

/// Symbols and emoji, as opposed to letters of the Latin, Greek and Cyrillic scripts.
fn is_pictograph(c: char) -> bool {
    c == '\u{a9}' || c == '\u{ae}' || u32::from(c) >= 0x203c
}

fn same_emoji(emoji: &str, query: &str) -> bool {
    let plain = |c: &char| *c != VARIATION_SELECTOR;
    emoji.chars().filter(plain).eq(query.chars().filter(plain))
}

fn code_points(emoji: &str) -> String {
    let points: Vec<String> = emoji.chars().map(|c| format!("U+{:04X}", u32::from(c))).collect();
    points.join(" ")
}

/// The Emojipedia page name of an emoji name: lowercase words joined by `-`, quotes and punctuation inside words
/// dropped, accents removed.
pub fn slug(name: &str) -> String {
    let name = name.replace("keycap: #", "keycap: number sign").replace("keycap: *", "keycap: asterisk");
    let mut out = String::with_capacity(name.len());
    let mut gap = false;
    for c in name.chars() {
        let c = match c {
            '\'' | '\u{2019}' | ':' | ',' | '.' | '&' => continue,
            '\u{c5}' | '\u{e5}' | '\u{e3}' => 'a',
            '\u{e7}' => 'c',
            '\u{e9}' => 'e',
            '\u{ed}' => 'i',
            '\u{f1}' => 'n',
            '\u{f4}' => 'o',
            '\u{fc}' => 'u',
            other => other.to_ascii_lowercase(),
        };
        if c.is_ascii_alphanumeric() {
            if gap && !out.is_empty() {
                out.push('-');
            }
            gap = false;
            out.push(c);
        } else {
            gap = true;
        }
    }
    out
}
