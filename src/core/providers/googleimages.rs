//! Google Images (6, 27). With a key: `SerpApi`'s `google_images` engine. Without one: Bing's image results, because
//! Google and Startpage answer scripted searches with a captcha.

use serde::Deserialize;

use super::botapi::unescape;
use super::sitesearch::{attribute, bing_challenge};
use super::{Ctx, Failure, MAX_RESULTS, Request, Response, Site, Step, encode};
use crate::core::answer::{Answer, Article, Content};

const KEY: &str = "SERPAPI_KEY";
const TITLE_CHARS: usize = 47;
const NOT_JPEG: [&str; 7] = [".png", ".gif", ".webp", ".svg", ".bmp", ".avif", ".ico"];
const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const KEEP_SECS: u32 = 300;
const TILE: &str = "class=\"iusc\"";

pub struct GoogleImages;

pub static GOOGLE_IMAGES: GoogleImages = GoogleImages;

/// Google Images without a key: the results of `bing.com/images/async`, the page Bing's image search loads.
pub struct GoogleImagesWeb;

pub static GOOGLE_IMAGES_WEB: GoogleImagesWeb = GoogleImagesWeb;

#[derive(Deserialize)]
struct Page {
    #[serde(default)]
    images_results: Vec<Image>,
}

#[derive(Deserialize)]
struct Image {
    #[serde(default)]
    title: String,
    #[serde(default)]
    thumbnail: String,
    #[serde(default)]
    original: String,
}

/// The data of one Bing image tile: its `m` attribute.
#[derive(Deserialize)]
struct Tile {
    #[serde(default)]
    t: String,
    #[serde(default)]
    murl: String,
    #[serde(default)]
    turl: String,
}

fn failure(status: u16) -> Option<Failure> {
    match status {
        200..=299 => None,
        429 => Some(Failure::RateLimited),
        401 | 403 => Some(Failure::Blocked),
        _ => Some(Failure::Changed),
    }
}

/// Telegram sends photos as JPEG; a link that names another image type is left out.
fn may_be_jpeg(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or(url).to_ascii_lowercase();
    url.starts_with("https://") && !NOT_JPEG.iter().any(|ext| path.ends_with(ext))
}

fn short(title: &str) -> String {
    if title.chars().count() <= TITLE_CHARS {
        return title.to_owned();
    }
    let mut cut: String = title.chars().take(TITLE_CHARS).collect();
    cut.push('…');
    cut
}

/// Photo results from `(title, original, thumbnail)` in page order; each id is `<position> 0`.
fn photos<'a>(ctx: &Ctx<'_>, images: impl Iterator<Item = (&'a str, &'a str, &'a str)>) -> Answer {
    let mut results = Vec::new();
    for (i, (title, original, thumbnail)) in images.enumerate() {
        if results.len() >= MAX_RESULTS {
            break;
        }
        if !may_be_jpeg(original) || thumbnail.is_empty() {
            continue;
        }
        let title = if title.is_empty() { "Image" } else { title };
        let article =
            Article::new(format!("{i} 0"), short(title), Content::Photo { url: original.to_owned(), caption: None })
                .description(title)
                .thumb(thumbnail);
        results.push(article);
    }
    let button = format!("Found {} results for '{}' query", results.len(), ctx.query);
    Answer { results, button: Some(button), next_offset: None }
}

/// The image tiles of a Bing image results page, in page order.
fn tiles(html: &str) -> Vec<Tile> {
    let mut tiles = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find(TILE) {
        let start = rest[..at].rfind('<').unwrap_or(0);
        let tag = &rest[start..];
        let tag = &tag[..tag.find('>').unwrap_or(tag.len())];
        let tile = attribute(tag, "m").and_then(|data| serde_json::from_str::<Tile>(&unescape(data)).ok());
        tiles.extend(tile);
        rest = &rest[at + TILE.len()..];
    }
    tiles
}

impl Site for GoogleImages {
    fn key(&self) -> Option<&'static str> {
        Some(KEY)
    }

    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let Some(key) = ctx.key else {
            return Step::Fail(Failure::NoKey);
        };
        let url = format!(
            "https://serpapi.com/search.json?engine=google_images&q={}&gl={}&hl=en&ijn=0&api_key={}",
            encode(ctx.query),
            encode(ctx.region),
            encode(key),
        );
        Step::Next { request: Request::get(url).keep(3600), carry: String::new() }
    }

    fn step(&self, ctx: &Ctx<'_>, _carry: &str, response: &Response) -> Step {
        if let Some(failure) = failure(response.status) {
            return Step::Fail(failure);
        }
        let Ok(page) = serde_json::from_slice::<Page>(&response.body) else {
            return Step::Fail(Failure::Changed);
        };
        let images = page.images_results.iter().map(|i| (i.title.as_str(), i.original.as_str(), i.thumbnail.as_str()));
        Step::Done(photos(ctx, images))
    }

    fn fallback(&self) -> Option<&'static dyn Site> {
        Some(&GOOGLE_IMAGES_WEB)
    }
}

impl Site for GoogleImagesWeb {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let url =
            format!("https://www.bing.com/images/async?q={}&first=0&count=50&mmasync=1&setlang=en", encode(ctx.query));
        let request = Request::get(url)
            .header("User-Agent", USER_AGENT)
            .header("Accept", "text/html")
            .header("Accept-Language", "en")
            .keep(KEEP_SECS);
        Step::Next { request, carry: String::new() }
    }

    fn step(&self, ctx: &Ctx<'_>, _carry: &str, response: &Response) -> Step {
        if let Some(failure) = failure(response.status) {
            return Step::Fail(failure);
        }
        let html = response.text();
        if html.trim().is_empty() {
            return Step::Done(photos(ctx, std::iter::empty()));
        }
        if bing_challenge(&html) {
            return Step::Fail(Failure::Blocked);
        }
        let tiles = tiles(&html);
        if tiles.is_empty() {
            return Step::Fail(Failure::Changed);
        }
        Step::Done(photos(ctx, tiles.iter().map(|t| (t.t.as_str(), t.murl.as_str(), t.turl.as_str()))))
    }
}
