//! `DailyMotion`: video search on the public REST API.

use serde::Deserialize;

use super::{Ctx, Failure, MAX_RESULTS, Request, Response, Site, Step, encode};
use crate::core::answer::{Answer, Article, Content, Post, Preview, escape};

pub static DAILYMOTION: Dailymotion = Dailymotion;

pub struct Dailymotion;

const LIMIT: usize = 10;
const LAST_PAGE: u32 = 100;

impl Site for Dailymotion {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let page = ctx.offset.parse::<u32>().ok().filter(|p| (1..=LAST_PAGE).contains(p)).unwrap_or(1);
        let url = format!(
            "https://api.dailymotion.com/videos?fields=duration,id,thumbnail_240_url,title,url&limit={LIMIT}&page={page}&search={}",
            encode(ctx.query)
        );
        Step::Next { request: Request::get(url), carry: page.to_string() }
    }

    fn step(&self, ctx: &Ctx<'_>, carry: &str, response: &Response) -> Step {
        let page = carry.parse::<u32>().unwrap_or(1);
        match parse(ctx.query, page, response) {
            Ok(answer) => Step::Done(answer),
            Err(failure) => Step::Fail(failure),
        }
    }
}

#[derive(Deserialize)]
struct Page {
    #[serde(default)]
    total: u64,
    #[serde(default)]
    has_more: bool,
    list: Vec<Video>,
}

#[derive(Deserialize)]
struct Video {
    #[serde(default)]
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    duration: u64,
    #[serde(default)]
    thumbnail_240_url: String,
    #[serde(default)]
    url: String,
}

fn failure(status: u16) -> Option<Failure> {
    match status {
        200..=299 => None,
        429 => Some(Failure::RateLimited),
        401 | 403 => Some(Failure::Blocked),
        500..=599 => Some(Failure::Network),
        _ => Some(Failure::Changed),
    }
}

fn clock(secs: u64) -> String {
    let (hours, minutes, seconds) = (secs / 3600, secs / 60 % 60, secs % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

fn short(query: &str) -> String {
    query.chars().take(30).collect()
}

fn parse(query: &str, page: u32, response: &Response) -> Result<Answer, Failure> {
    if let Some(failure) = failure(response.status) {
        return Err(failure);
    }
    let found: Page = serde_json::from_slice(&response.body).map_err(|_| Failure::Changed)?;
    let mut results: Vec<Article> = Vec::new();
    for video in found.list {
        if video.id.is_empty() || video.title.is_empty() || !video.url.starts_with("https://") {
            continue;
        }
        let id = format!("DM {}", video.id);
        if id.len() > 64 || results.iter().any(|a| a.id == id) {
            continue;
        }
        let duration = format!("Duration: {}", clock(video.duration));
        let html = format!("<b><a href=\"{}\">{}</a></b>\n{duration}", escape(&video.url), escape(&video.title));
        let post = Post::new(html).preview(Preview::Url(video.url.clone()));
        let mut article = Article::new(id, video.title, Content::Text(post)).description(duration).url(video.url);
        if !video.thumbnail_240_url.is_empty() {
            article = article.thumb(video.thumbnail_240_url);
        }
        results.push(article);
        if results.len() == MAX_RESULTS {
            break;
        }
    }
    let button = if results.is_empty() {
        format!("No results for '{}'", short(query))
    } else {
        format!("Found {} / {} results for '{}' query", results.len(), found.total, short(query))
    };
    let next_offset = (found.has_more && page < LAST_PAGE && !results.is_empty()).then(|| (page + 1).to_string());
    Ok(Answer { results, button: Some(button), next_offset })
}
