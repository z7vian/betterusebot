//! GIPHY (GIFs, 35): the documented search API, which needs `GIPHY_KEY`. Without it, the GIFs giphy.com embeds in
//! its search page, in the API's format. Only the first 25 are on the page, so paging walks through them ten at a time.

use serde::Deserialize;

use super::{Ctx, Failure, Request, Response, Site, Step, encode, flight, script_json};
use crate::core::answer::{Answer, Article, Content};

const PAGE: usize = 10;
const KEEP_SECS: u32 = 300;
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:128.0) Gecko/20100101 Firefox/128.0";

/// Where the search page's GIF list starts in its streamed data.
const MARKER: &str = "\"initialGifs\":";

pub static GIPHY: Giphy = Giphy;
pub static GIPHY_WEB: GiphyWeb = GiphyWeb;

pub struct Giphy;
pub struct GiphyWeb;

#[derive(Deserialize)]
struct Page {
    data: Vec<Gif>,
    #[serde(default)]
    pagination: Pagination,
}

#[derive(Default, Deserialize)]
struct Pagination {
    #[serde(default)]
    total_count: usize,
}

#[derive(Deserialize)]
struct Gif {
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    alt_text: String,
    #[serde(default)]
    images: Images,
}

#[derive(Default, Deserialize)]
struct Images {
    original: Option<Original>,
    #[serde(rename = "480w_still")]
    still: Option<Still>,
}

#[derive(Deserialize)]
struct Original {
    #[serde(default)]
    mp4: String,
    #[serde(default)]
    width: String,
    #[serde(default)]
    height: String,
}

#[derive(Deserialize)]
struct Still {
    #[serde(default)]
    url: String,
}

impl Site for Giphy {
    fn key(&self) -> Option<&'static str> {
        Some("GIPHY_KEY")
    }

    fn fallback(&self) -> Option<&'static dyn Site> {
        Some(&GIPHY_WEB)
    }

    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let Some(key) = ctx.key else { return Step::Fail(Failure::NoKey) };
        let offset = ctx.offset.parse::<usize>().unwrap_or(0);
        let url = format!(
            "https://api.giphy.com/v1/gifs/search?api_key={}&q={}&limit={PAGE}&offset={offset}&rating=pg-13&lang=en",
            encode(key),
            encode(ctx.query),
        );
        Step::Next { request: Request::get(url).header("Accept", "application/json"), carry: String::new() }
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

impl Site for GiphyWeb {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let words: Vec<String> = ctx.query.split_whitespace().map(encode).collect();
        let url = format!("https://giphy.com/search/{}", words.join("-"));
        let request = Request::get(url).header("User-Agent", USER_AGENT).header("Accept", "text/html").keep(KEEP_SECS);
        Step::Next { request, carry: String::new() }
    }

    fn step(&self, ctx: &Ctx<'_>, _carry: &str, response: &Response) -> Step {
        if let Some(failure) = failure(response.status) {
            return Step::Fail(failure);
        }
        match parse_page(ctx, &response.text()) {
            Some(answer) => Step::Done(answer),
            None => Step::Fail(Failure::Changed),
        }
    }
}

fn failure(status: u16) -> Option<Failure> {
    match status {
        200 => None,
        429 => Some(Failure::RateLimited),
        401 | 403 => Some(Failure::Blocked),
        _ => Some(Failure::Network),
    }
}

fn article(gif: Gif) -> Option<Article> {
    let original = gif.images.original?;
    if original.mp4.is_empty() {
        return None;
    }
    let title = if gif.title.is_empty() { "GIF".to_owned() } else { gif.title };
    let mut article = Article::new(
        gif.id,
        title,
        Content::Mpeg4Gif {
            url: original.mp4,
            width: original.width.parse().unwrap_or(0),
            height: original.height.parse().unwrap_or(0),
            caption: None,
        },
    );
    if let Some(still) = gif.images.still.filter(|s| !s.url.is_empty()) {
        article = article.thumb(still.url);
    }
    if !gif.alt_text.trim().is_empty() {
        article = article.description(gif.alt_text.trim());
    }
    Some(article)
}

fn parse(ctx: &Ctx<'_>, body: &[u8]) -> Option<Answer> {
    let page: Page = serde_json::from_slice(body).ok()?;
    let offset = ctx.offset.parse::<usize>().unwrap_or(0);
    let seen = page.data.len();
    let results: Vec<Article> = page.data.into_iter().filter_map(article).collect();
    let next = offset + seen;
    let next_offset = (seen > 0 && next < page.pagination.total_count).then(|| next.to_string());
    let button = format!("Displaying {} / {} results for '{}'", results.len(), page.pagination.total_count, ctx.query);
    Some(Answer { results, button: Some(button), next_offset })
}

fn parse_page(ctx: &Ctx<'_>, html: &str) -> Option<Answer> {
    let gifs: Vec<Gif> = serde_json::from_value(script_json(&flight(html), MARKER)?).ok()?;
    let offset = ctx.offset.parse::<usize>().unwrap_or(0);
    let total = gifs.len();
    let results: Vec<Article> = gifs.into_iter().skip(offset).take(PAGE).filter_map(article).collect();
    let next = offset + PAGE;
    let next_offset = (next < total).then(|| next.to_string());
    let button = format!("Displaying {} results for '{}'", results.len(), ctx.query);
    Some(Answer { results, button: Some(button), next_offset })
}
