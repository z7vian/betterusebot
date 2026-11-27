//! GIPHY (GIFs, 35): the documented search API, which needs `GIPHY_KEY`.

use serde::Deserialize;

use super::{Ctx, Failure, Request, Response, Site, Step, encode};
use crate::core::answer::{Answer, Article, Content};

const PAGE: usize = 10;

pub static GIPHY: Giphy = Giphy;

pub struct Giphy;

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
        match response.status {
            200 => {}
            429 => return Step::Fail(Failure::RateLimited),
            401 | 403 => return Step::Fail(Failure::Blocked),
            _ => return Step::Fail(Failure::Network),
        }
        match parse(ctx, &response.body) {
            Some(answer) => Step::Done(answer),
            None => Step::Fail(Failure::Changed),
        }
    }
}

fn parse(ctx: &Ctx<'_>, body: &[u8]) -> Option<Answer> {
    let page: Page = serde_json::from_slice(body).ok()?;
    let offset = ctx.offset.parse::<usize>().unwrap_or(0);
    let seen = page.data.len();
    let results: Vec<Article> = page
        .data
        .into_iter()
        .filter_map(|gif| {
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
        })
        .collect();
    let next = offset + seen;
    let next_offset = (seen > 0 && next < page.pagination.total_count).then(|| next.to_string());
    let button = format!("Displaying {} / {} results for '{}'", results.len(), page.pagination.total_count, ctx.query);
    Some(Answer { results, button: Some(button), next_offset })
}
