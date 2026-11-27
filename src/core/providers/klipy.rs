//! KLIPY (GIFs, 44): the documented search API, which needs `KLIPY_KEY`.

use serde::Deserialize;

use super::{Ctx, Failure, Request, Response, Site, Step, encode};
use crate::core::answer::{Answer, Article, Content};

const PAGE: usize = 10;

pub static KLIPY: Klipy = Klipy;

pub struct Klipy;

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

    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let Some(key) = ctx.key else { return Step::Fail(Failure::NoKey) };
        let page = ctx.offset.parse::<usize>().unwrap_or(1).max(1);
        let url = format!(
            "https://api.klipy.com/api/v1/{}/gifs/search?q={}&page={page}&per_page={PAGE}&customer_id=betterusebot&content_filter=medium",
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
