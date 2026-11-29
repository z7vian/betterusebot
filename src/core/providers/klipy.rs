//! KLIPY (GIFs, 44): the documented search API, which needs `KLIPY_KEY`. Without it, the same API with the key
//! klipy.com's own pages search with, read from the script every page loads.

use serde::Deserialize;

use super::{Ctx, Failure, Request, Response, Site, Step, encode};
use crate::core::answer::{Answer, Article, Content};

const PAGE: usize = 10;
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:128.0) Gecko/20100101 Firefox/128.0";

/// A small klipy.com page that loads the script holding the site's key.
const SITE_PAGE: &str = "https://klipy.com/categories";
/// The path of that script, up to its build hash.
const SCRIPT: &str = "/_next/static/chunks/main-app-";
/// Length of the site's key: ASCII letters and digits.
const KEY_LEN: usize = 64;
/// How long the page and the script are reused; the script changes only with a new build of the site.
const KEEP_SECS: u32 = 3600;

pub static KLIPY: Klipy = Klipy;
pub static KLIPY_WEB: KlipyWeb = KlipyWeb;

pub struct Klipy;
pub struct KlipyWeb;

#[derive(Deserialize)]
struct Body {
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    data: Vec<Item>,
    #[serde(default)]
    has_next: bool,
}

#[derive(Deserialize)]
struct Item {
    id: serde_json::Number,
    #[serde(default)]
    title: String,
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    file: Files,
}

#[derive(Default, Deserialize)]
struct Files {
    hd: Option<Size>,
    md: Option<Size>,
    sm: Option<Size>,
    xs: Option<Size>,
}

#[derive(Default, Deserialize)]
struct Size {
    mp4: Option<Media>,
    jpg: Option<Media>,
}

#[derive(Deserialize)]
struct Media {
    url: String,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
}

impl Site for Klipy {
    fn key(&self) -> Option<&'static str> {
        Some("KLIPY_KEY")
    }

    fn fallback(&self) -> Option<&'static dyn Site> {
        Some(&KLIPY_WEB)
    }

    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let Some(key) = ctx.key else { return Step::Fail(Failure::NoKey) };
        Step::Next { request: search(ctx, key), carry: String::new() }
    }

    fn step(&self, ctx: &Ctx<'_>, _carry: &str, response: &Response) -> Step {
        if let Some(failure) = failure(response.status) {
            return Step::Fail(failure);
        }
        match parse(ctx, &response.body) {
            Some(answer) => Step::Done(answer),
            None => Step::Fail(Failure::Changed),
        }
    }
}

/// Steps: the site page, then its script, then the search; `carry` names the response being read.
impl Site for KlipyWeb {
    fn start(&self, _ctx: &Ctx<'_>) -> Step {
        let request = Request::get(SITE_PAGE).header("User-Agent", USER_AGENT).header("Accept", "text/html");
        Step::Next { request: request.keep(KEEP_SECS), carry: "page".to_owned() }
    }

    fn step(&self, ctx: &Ctx<'_>, carry: &str, response: &Response) -> Step {
        if carry == "search" {
            return KLIPY.step(ctx, carry, response);
        }
        if let Some(failure) = failure(response.status) {
            return Step::Fail(failure);
        }
        let text = response.text();
        if carry == "page" {
            let Some(path) = script_path(&text) else { return Step::Fail(Failure::Changed) };
            let request = Request::get(format!("https://klipy.com{path}")).header("User-Agent", USER_AGENT);
            return Step::Next { request: request.keep(KEEP_SECS), carry: "script".to_owned() };
        }
        match site_key(&text) {
            Some(key) => {
                let request = search(ctx, key).header("User-Agent", USER_AGENT);
                Step::Next { request, carry: "search".to_owned() }
            }
            None => Step::Fail(Failure::Changed),
        }
    }
}

fn search(ctx: &Ctx<'_>, key: &str) -> Request {
    let page = ctx.offset.parse::<usize>().unwrap_or(1).max(1);
    let url = format!(
        "https://api.klipy.com/api/v1/{}/gifs/search?q={}&page={page}&per_page={PAGE}&customer_id=betterusebot&content_filter=medium",
        encode(key),
        encode(ctx.query),
    );
    Request::get(url).header("Accept", "application/json")
}

fn failure(status: u16) -> Option<Failure> {
    match status {
        200 => None,
        429 => Some(Failure::RateLimited),
        401 | 403 => Some(Failure::Blocked),
        _ => Some(Failure::Network),
    }
}

/// The path of the script that holds the site's key, from the page that loads it.
fn script_path(html: &str) -> Option<&str> {
    let start = html.find(SCRIPT)?;
    let end = start + html[start..].find(".js")? + ".js".len();
    let path = &html[start..end];
    path.bytes().all(|b| b.is_ascii_alphanumeric() || b"/_-.".contains(&b)).then_some(path)
}

/// The first string literal in the script that has the shape of the site's key.
fn site_key(script: &str) -> Option<&str> {
    script.match_indices("=\"").find_map(|(at, _)| {
        let value = script.get(at + 2..at + 2 + KEY_LEN)?;
        let closed = script.as_bytes().get(at + 2 + KEY_LEN) == Some(&b'"');
        (closed && value.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(value)
    })
}

fn parse(ctx: &Ctx<'_>, body: &[u8]) -> Option<Answer> {
    let body: Body = serde_json::from_slice(body).ok()?;
    let page = ctx.offset.parse::<usize>().unwrap_or(1).max(1);
    let results: Vec<Article> = body
        .data
        .data
        .into_iter()
        .filter(|item| item.kind != "ad")
        .filter_map(|item| {
            let sizes = [&item.file.hd, &item.file.md, &item.file.sm, &item.file.xs];
            let video = sizes.iter().find_map(|s| s.as_ref()?.mp4.as_ref())?;
            let thumb = [&item.file.xs, &item.file.sm, &item.file.md, &item.file.hd]
                .iter()
                .find_map(|s| s.as_ref()?.jpg.as_ref())
                .map(|m| m.url.clone());
            let title = if item.title.is_empty() { "GIF".to_owned() } else { item.title };
            let mut article = Article::new(
                item.id.to_string(),
                title,
                Content::Mpeg4Gif { url: video.url.clone(), width: video.width, height: video.height, caption: None },
            );
            if let Some(thumb) = thumb {
                article = article.thumb(thumb);
            }
            Some(article)
        })
        .collect();
    let next_offset = body.data.has_next.then(|| (page + 1).to_string());
    let button = format!("Displaying {} results for '{}'", results.len(), ctx.query);
    Some(Answer { results, button: Some(button), next_offset })
}
