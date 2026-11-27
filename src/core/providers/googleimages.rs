//! Google Images (6, 27) through `SerpApi`'s `google_images` engine.

use serde::Deserialize;

use super::{Ctx, Failure, MAX_RESULTS, Request, Response, Site, Step, encode};
use crate::core::answer::{Answer, Article, Content};

const KEY: &str = "SERPAPI_KEY";
const TITLE_CHARS: usize = 47;
const NOT_JPEG: [&str; 7] = [".png", ".gif", ".webp", ".svg", ".bmp", ".avif", ".ico"];

pub struct GoogleImages;

pub static GOOGLE_IMAGES: GoogleImages = GoogleImages;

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
        let mut results = Vec::new();
        for (i, image) in page.images_results.iter().enumerate() {
            if results.len() >= MAX_RESULTS {
                break;
            }
            if !may_be_jpeg(&image.original) || image.thumbnail.is_empty() {
                continue;
            }
            let title = if image.title.is_empty() { "Image" } else { image.title.as_str() };
            let article = Article::new(
                format!("{i} 0"),
                short(title),
                Content::Photo { url: image.original.clone(), caption: None },
            )
            .description(title)
            .thumb(image.thumbnail.clone());
            results.push(article);
        }
        let button = format!("Found {} results for '{}' query", results.len(), ctx.query);
        Step::Done(Answer { results, button: Some(button), next_offset: None })
    }
}
