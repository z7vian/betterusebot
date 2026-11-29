//! Vimeo: video search through the official API, with an app token, or with the token vimeo.com hands its own
//! pages when no app token is set.

use serde::Deserialize;

use super::{Ctx, Failure, MAX_RESULTS, Request, Response, Site, Step, encode};
use crate::core::answer::{Answer, Article, Content, Post, Preview, escape};

pub static VIMEO: Vimeo = Vimeo;
pub static VIMEO_WEB: VimeoWeb = VimeoWeb;

pub struct Vimeo;

/// Keyless Vimeo: fetches the website's anonymous viewer token, then runs the same API search with it.
pub struct VimeoWeb;

const PER_PAGE: usize = 10;
const FIELDS: &str = "uri,name,link,duration,pictures.base_link,user.name";
const TOKEN_URL: &str = "https://vimeo.com/_next/viewer";
/// The viewer token lives about 15 minutes; reuse it well inside that.
const TOKEN_KEEP_SECS: u32 = 600;
const TOKEN_CARRY: &str = "token:";
const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

impl Site for Vimeo {
    fn key(&self) -> Option<&'static str> {
        Some("VIMEO_TOKEN")
    }

    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let Some(token) = ctx.key else { return Step::Fail(Failure::NoKey) };
        search(ctx, format!("bearer {token}"))
    }

    fn step(&self, ctx: &Ctx<'_>, carry: &str, response: &Response) -> Step {
        let page = carry.parse::<u32>().unwrap_or(1);
        match parse(ctx.query, page, response) {
            Ok(answer) => Step::Done(answer),
            Err(failure) => Step::Fail(failure),
        }
    }

    fn fallback(&self) -> Option<&'static dyn Site> {
        Some(&VIMEO_WEB)
    }
}

impl Site for VimeoWeb {
    fn key(&self) -> Option<&'static str> {
        None
    }

    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let request = Request::get(TOKEN_URL)
            .header("User-Agent", USER_AGENT)
            .header("Accept", "application/json")
            .keep(TOKEN_KEEP_SECS);
        Step::Next { request, carry: format!("{TOKEN_CARRY}{}", page(ctx)) }
    }

    fn step(&self, ctx: &Ctx<'_>, carry: &str, response: &Response) -> Step {
        if carry.starts_with(TOKEN_CARRY) {
            if let Some(failure) = failure(response.status) {
                return Step::Fail(failure);
            }
            return match serde_json::from_slice::<Viewer>(&response.body) {
                Ok(Viewer { jwt }) if !jwt.is_empty() => search(ctx, format!("jwt {jwt}")),
                _ => Step::Fail(Failure::Changed),
            };
        }
        VIMEO.step(ctx, carry, response)
    }
}

#[derive(Deserialize)]
struct Viewer {
    #[serde(default)]
    jwt: String,
}

fn page(ctx: &Ctx<'_>) -> u32 {
    ctx.offset.parse::<u32>().ok().filter(|p| *p > 0).unwrap_or(1)
}

/// The API search request; `authorization` is the full header value.
fn search(ctx: &Ctx<'_>, authorization: String) -> Step {
    let page = page(ctx);
    let url = format!(
        "https://api.vimeo.com/videos?query={}&page={page}&per_page={PER_PAGE}&fields={}",
        encode(ctx.query),
        encode(FIELDS)
    );
    let request = Request::get(url)
        .header("Authorization", authorization)
        .header("Accept", "application/vnd.vimeo.*+json;version=3.4");
    Step::Next { request, carry: page.to_string() }
}

#[derive(Deserialize)]
struct Page {
    #[serde(default)]
    total: u64,
    #[serde(default)]
    paging: Option<Paging>,
    data: Vec<Video>,
}

#[derive(Deserialize)]
struct Paging {
    #[serde(default)]
    next: Option<String>,
}

#[derive(Deserialize)]
struct Video {
    #[serde(default)]
    uri: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    link: String,
    #[serde(default)]
    duration: u64,
    #[serde(default)]
    pictures: Option<Pictures>,
    #[serde(default)]
    user: Option<User>,
}

#[derive(Deserialize)]
struct Pictures {
    #[serde(default)]
    base_link: String,
}

#[derive(Deserialize)]
struct User {
    #[serde(default)]
    name: String,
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
    let more = found.paging.and_then(|p| p.next).is_some();
    let mut results: Vec<Article> = Vec::new();
    for video in found.data {
        let number = video.uri.trim_start_matches("/videos/");
        if number.is_empty() || video.name.is_empty() || !video.link.starts_with("https://") {
            continue;
        }
        let id = format!("VM {number}");
        if results.iter().any(|a| a.id == id) {
            continue;
        }
        let mut description = format!("Duration: {}", clock(video.duration));
        let author = video.user.map(|u| u.name).filter(|n| !n.is_empty());
        if let Some(author) = &author {
            description.push_str(" | ");
            description.push_str(author);
        }
        let mut details = format!("Duration: {}", clock(video.duration));
        if let Some(author) = &author {
            details.push_str("\nBy ");
            details.push_str(&escape(author));
        }
        let html = format!(
            "<b><a href=\"{}\">{}</a></b>\n<blockquote expandable>{details}</blockquote>",
            escape(&video.link),
            escape(&video.name)
        );
        let post = Post::new(html).preview(Preview::Url(video.link.clone()));
        let mut article = Article::new(id, video.name, Content::Text(post)).description(description).url(video.link);
        if let Some(thumb) = video.pictures.map(|p| p.base_link).filter(|t| !t.is_empty()) {
            article = article.thumb(thumb);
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
    let next_offset = (more && !results.is_empty()).then(|| (page + 1).to_string());
    Ok(Answer { results, button: Some(button), next_offset })
}
