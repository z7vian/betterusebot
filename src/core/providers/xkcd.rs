//! XKCD Comics (category 1, provider 23): a number opens that comic; any other text is searched in the titles of the
//! archive page.

use std::cmp::Reverse;

use serde::Deserialize;

use super::botapi::{bad_status, rank, shorten, unescape};
use super::{Ctx, Failure, MAX_RESULTS, Request, Response, Site, Step};
use crate::core::answer::{Answer, Article, Content, Post, Preview, escape};

const SITE_URL: &str = "https://xkcd.com";
const ARCHIVE_URL: &str = "https://xkcd.com/archive/";
const ARCHIVE_KEEP_SECS: u32 = 3_600;
/// A published comic never changes.
const COMIC_KEEP_SECS: u32 = 2_592_000;
const PAGE_SIZE: usize = 10;
const ALT_CHARS: usize = 200;
/// Tags the archive wraps around parts of a title; any other `<tag>` in a title is part of the title.
const MARKUP: [&str; 10] = ["span", "b", "i", "em", "strong", "u", "sub", "sup", "a", "br"];

pub struct Xkcd;

pub static XKCD: Xkcd = Xkcd;

const COMIC: &str = "comic";
const ARCHIVE: &str = "archive";

impl Site for Xkcd {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let digits = ctx.query.strip_prefix('#').unwrap_or(ctx.query).trim();
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Step::Next {
                request: Request::get(ARCHIVE_URL).keep(ARCHIVE_KEEP_SECS),
                carry: ARCHIVE.to_owned(),
            };
        }
        match digits.parse::<u32>() {
            Ok(number) if number > 0 => Step::Next {
                request: Request::get(format!("{SITE_URL}/{number}/info.0.json")).keep(COMIC_KEEP_SECS),
                carry: COMIC.to_owned(),
            },
            _ => Step::Done(not_found(ctx.query)),
        }
    }

    fn step(&self, ctx: &Ctx<'_>, carry: &str, response: &Response) -> Step {
        if carry == COMIC && response.status == 404 {
            return Step::Done(not_found(ctx.query));
        }
        if let Some(failure) = bad_status(response.status) {
            return Step::Fail(failure);
        }
        let answer = if carry == COMIC {
            comic_answer(ctx.query, &response.body)
        } else {
            archive_answer(ctx.query, ctx.offset, &response.text())
        };
        answer.map_or(Step::Fail(Failure::Changed), Step::Done)
    }
}

fn not_found(query: &str) -> Answer {
    Answer { results: Vec::new(), button: Some(format!("XKCD '{query}' Not Found")), next_offset: None }
}

fn found(query: &str, results: Vec<Article>, next_offset: Option<String>, total: usize) -> Answer {
    if results.is_empty() {
        return not_found(query);
    }
    Answer { results, button: Some(format!("XKCD '{query}' Found {total} results")), next_offset }
}

fn page_url(number: u32) -> String {
    format!("{SITE_URL}/{number}/")
}

/// `<b><a href="…">#614: Woodpecker</a></b>`, the link that makes Telegram show the comic.
fn headline(number: u32, title: &str) -> String {
    format!("<b><a href=\"{}\">#{number}: {}</a></b>", page_url(number), escape(title))
}

fn article(number: u32, title: &str, html: String) -> Article {
    let url = page_url(number);
    let post = Post::new(html).preview(Preview::Url(url.clone()));
    Article::new(format!("xkcd {number}"), format!("#{number}: {title}"), Content::Text(post)).url(url)
}

/// One comic of `info.0.json`.
#[derive(Deserialize)]
struct Comic {
    #[serde(default)]
    num: u32,
    #[serde(default)]
    safe_title: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    alt: String,
    #[serde(default)]
    img: String,
    #[serde(default)]
    year: String,
    #[serde(default)]
    month: String,
    #[serde(default)]
    day: String,
}

fn comic_answer(query: &str, body: &[u8]) -> Option<Answer> {
    let comic: Comic = serde_json::from_slice(body).ok()?;
    let title = if comic.safe_title.is_empty() { &comic.title } else { &comic.safe_title };
    if comic.num == 0 || title.is_empty() {
        return None;
    }
    let alt = comic.alt.trim();
    let mut html = headline(comic.num, title);
    if !alt.is_empty() {
        html = format!("{html}\n<blockquote expandable>{}</blockquote>", escape(alt));
    }
    let mut result = article(comic.num, title, html);
    result.description =
        Some(if alt.is_empty() { date(&comic.year, &comic.month, &comic.day) } else { shorten(alt, ALT_CHARS) });
    if !comic.img.is_empty() {
        result.thumb = Some(comic.img);
    }
    Some(found(query, vec![result], None, 1))
}

/// `2009-07-24` from the strings the JSON gives.
fn date(year: &str, month: &str, day: &str) -> String {
    format!("{year}-{month:0>2}-{day:0>2}")
}

/// One line of the archive page.
struct Strip {
    number: u32,
    date: String,
    title: String,
}

fn archive_answer(query: &str, offset: &str, html: &str) -> Option<Answer> {
    let strips = parse_archive(html);
    if strips.is_empty() {
        return None;
    }
    let mut hits: Vec<(u8, Reverse<u32>, usize)> = strips
        .iter()
        .enumerate()
        .filter_map(|(at, strip)| Some((rank(&strip.title, query)?, Reverse(strip.number), at)))
        .collect();
    hits.sort_unstable();
    let from = offset.parse::<usize>().unwrap_or(0);
    let results = hits
        .iter()
        .skip(from)
        .take(PAGE_SIZE.min(MAX_RESULTS))
        .map(|&(_, _, at)| {
            let strip = &strips[at];
            article(strip.number, &strip.title, headline(strip.number, &strip.title)).description(strip.date.clone())
        })
        .collect();
    let next = from.saturating_add(PAGE_SIZE);
    Some(found(query, results, (next < hits.len()).then(|| next.to_string()), hits.len()))
}

/// Every `<a href="/614/" title="2009-7-24">Woodpecker</a>` of the archive page.
fn parse_archive(html: &str) -> Vec<Strip> {
    let mut strips = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find("<a href=\"/") {
        rest = &rest[at + 10..];
        let (digits, tail) = rest.split_at(rest.bytes().take_while(u8::is_ascii_digit).count());
        let Some(tail) = tail.strip_prefix("/\" title=\"") else { continue };
        let Some(date_end) = tail.find('"') else { break };
        let (stamp, tail) = (&tail[..date_end], &tail[date_end..]);
        let Some(tail) = tail.strip_prefix("\">") else { continue };
        let Some(title_end) = tail.find("</a>") else { break };
        rest = &tail[title_end..];
        if let Ok(number) = digits.parse() {
            strips.push(Strip {
                number,
                date: archive_date(stamp),
                title: unescape(&strip_markup(&tail[..title_end])),
            });
        }
    }
    strips
}

/// `2009-07-24` from the archive's `2009-7-24`; anything else stays as it is.
fn archive_date(stamp: &str) -> String {
    let mut parts = stamp.split('-');
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(year), Some(month), Some(day), None) => date(year, month, day),
        _ => stamp.to_owned(),
    }
}

/// `text` without the formatting tags of [`MARKUP`]; other `<…>` stay, as the archive has titles like `<City>-Style`.
fn strip_markup(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        let tail = &rest[open..];
        match tail.find('>') {
            Some(close) if is_markup(&tail[1..close]) => rest = &tail[close + 1..],
            _ => {
                out.push('<');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn is_markup(tag: &str) -> bool {
    let name = tag.trim_start_matches('/').split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
    MARKUP.iter().any(|markup| name.eq_ignore_ascii_case(markup))
}
