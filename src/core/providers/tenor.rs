//! Tenor (GIFs, 43): the data tenor.com embeds in its search page. Only the first 50 results are on the page, so
//! paging walks through them ten at a time.

use std::collections::HashMap;

use serde::Deserialize;

use super::{Ctx, Failure, Request, Response, Site, Step, encode, script_json};
use crate::core::answer::{Answer, Article, Content};

const PAGE: usize = 10;
const KEEP_SECS: u32 = 300;

pub static TENOR: Tenor = Tenor;

pub struct Tenor;

#[derive(Deserialize)]
struct Store {
    universal: Universal,
}

#[derive(Deserialize)]
struct Universal {
    search: HashMap<String, Search>,
}

#[derive(Deserialize)]
struct Search {
    results: Vec<Gif>,
}

#[derive(Deserialize)]
struct Gif {
    id: String,
    #[serde(default)]
    h1_title: String,
    #[serde(default)]
    content_description: String,
    #[serde(default)]
    media_formats: Formats,
}

#[derive(Default, Deserialize)]
struct Formats {
    mp4: Option<Media>,
    gifpreview: Option<Media>,
}

#[derive(Deserialize)]
struct Media {
    url: String,
    #[serde(default)]
    dims: Vec<u32>,
}

fn slug(query: &str) -> String {
    let words: Vec<String> = query.split_whitespace().map(|w| encode(&w.to_lowercase())).collect();
    words.join("-")
}

impl Site for Tenor {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let url = format!("https://tenor.com/search/{}-gifs", slug(ctx.query));
        Step::Next { request: Request::get(url).header("Accept", "text/html").keep(KEEP_SECS), carry: String::new() }
    }

    fn step(&self, ctx: &Ctx<'_>, _carry: &str, response: &Response) -> Step {
        match response.status {
            200 => {}
            429 => return Step::Fail(Failure::RateLimited),
            401 | 403 => return Step::Fail(Failure::Blocked),
            _ => return Step::Fail(Failure::Network),
        }
        match parse(ctx, &response.text()) {
            Some(answer) => Step::Done(answer),
            None => Step::Fail(Failure::Changed),
        }
    }
}

fn parse(ctx: &Ctx<'_>, html: &str) -> Option<Answer> {
    let cache = script_json(html, "id=\"store-cache\"")?;
    let store: Store = serde_json::from_value(cache).ok()?;
    let search = store.universal.search.into_values().next()?;
    let offset = ctx.offset.parse::<usize>().unwrap_or(0);
    let total = search.results.len();
    let results: Vec<Article> = search
        .results
        .into_iter()
        .skip(offset)
        .take(PAGE)
        .filter_map(|gif| {
            let video = gif.media_formats.mp4?;
            let (width, height) = match video.dims[..] {
                [w, h, ..] => (w, h),
                _ => (0, 0),
            };
            let title = if gif.h1_title.is_empty() { "GIF".to_owned() } else { gif.h1_title };
            let mut article =
                Article::new(gif.id, title, Content::Mpeg4Gif { url: video.url, width, height, caption: None });
            if let Some(preview) = gif.media_formats.gifpreview {
                article = article.thumb(preview.url);
            }
            if !gif.content_description.is_empty() {
                article = article.description(gif.content_description);
            }
            Some(article)
        })
        .collect();
    let next = offset + PAGE;
    let next_offset = (next < total).then(|| next.to_string());
    let button = format!("Displaying {} results for '{}'", results.len(), ctx.query);
    Some(Answer { results, button: Some(button), next_offset })
}
