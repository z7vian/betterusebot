//! dev.to articles through the public Forem search API: title, short description and a link back.

use serde::Deserialize;

use super::{Ctx, Failure, Request, Response, Site, Step, encode};
use crate::core::answer::{Answer, Article, Content, Post, Preview, escape};

const PAGE: u64 = 10;
/// The API serves page numbers up to 1000 without a key.
const LAST_PAGE: u64 = 1000;

pub struct Devto;

pub static DEVTO: Devto = Devto;

impl Site for Devto {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let url = format!(
            "https://dev.to/api/articles/search?q={}&per_page={PAGE}&page={}",
            encode(ctx.query),
            offset(ctx) / PAGE + 1
        );
        Step::Next { request: Request::get(url).header("Accept", "application/json").keep(120), carry: String::new() }
    }

    fn step(&self, ctx: &Ctx<'_>, _carry: &str, response: &Response) -> Step {
        match page(ctx.query, offset(ctx), response) {
            Ok(answer) => Step::Done(answer),
            Err(failure) => Step::Fail(failure),
        }
    }
}

fn offset(ctx: &Ctx<'_>) -> u64 {
    ctx.offset.parse::<u64>().unwrap_or(0).min((LAST_PAGE - 1) * PAGE)
}

#[derive(Deserialize)]
struct Item {
    id: u64,
    title: String,
    #[serde(default)]
    description: Option<String>,
    url: String,
    #[serde(default)]
    readable_publish_date: Option<String>,
    #[serde(default)]
    reading_time_minutes: Option<u32>,
    #[serde(default)]
    tag_list: Vec<String>,
    #[serde(default)]
    cover_image: Option<String>,
    #[serde(default)]
    social_image: Option<String>,
    #[serde(default)]
    user: Author,
}

#[derive(Default, Deserialize)]
struct Author {
    #[serde(default)]
    name: Option<String>,
}

fn page(query: &str, offset: u64, response: &Response) -> Result<Answer, Failure> {
    match response.status {
        200..=299 => {}
        429 => return Err(Failure::RateLimited),
        401 | 403 => return Err(Failure::Blocked),
        _ => return Err(Failure::Changed),
    }
    let items: Vec<Item> = serde_json::from_slice(&response.body).map_err(|_| Failure::Changed)?;
    let full = items.len() as u64 == PAGE;
    let results: Vec<Article> = items.into_iter().map(article).collect();
    let mut shown: String = query.chars().take(24).collect();
    if query.chars().count() > 24 {
        shown.push('…');
    }
    Ok(Answer {
        button: Some(format!("Displaying {} results for '{shown}'", results.len())),
        next_offset: (full && offset / PAGE + 1 < LAST_PAGE).then(|| (offset + PAGE).to_string()),
        results,
    })
}

fn article(item: Item) -> Article {
    let mut html = format!("<b><a href=\"{}\">{}</a></b>", escape(&item.url), escape(&item.title));
    let description = item.description.as_deref().map(str::trim).filter(|d| !d.is_empty());
    if let Some(description) = description {
        html.push('\n');
        html.push_str(&escape(description));
    }
    let mut facts: Vec<String> = Vec::new();
    if let Some(name) = item.user.name.as_deref().filter(|n| !n.is_empty()) {
        facts.push(format!("by {}", escape(name)));
    }
    if let Some(date) = item.readable_publish_date.as_deref().filter(|d| !d.is_empty()) {
        facts.push(escape(date));
    }
    if let Some(minutes) = item.reading_time_minutes {
        facts.push(format!("{minutes} min read"));
    }
    let tags: Vec<String> = item
        .tag_list
        .iter()
        .map(|t| t.chars().filter(|c| c.is_alphanumeric() || *c == '_').collect::<String>())
        .filter(|t| !t.is_empty())
        .map(|t| format!("#{t}"))
        .collect();
    if !tags.is_empty() {
        facts.push(tags.join(" "));
    }
    if !facts.is_empty() {
        html.push_str("\n\n");
        html.push_str(&facts.join(" · "));
    }
    let post = Post::new(html).preview(Preview::Url(item.url.clone()));
    let mut article = Article::new(format!("devto_{}", item.id), item.title, Content::Text(post)).url(item.url);
    if let Some(description) = description {
        article = article.description(description);
    }
    let image = item.cover_image.filter(|u| !u.is_empty()).or(item.social_image.filter(|u| !u.is_empty()));
    if let Some(image) = image {
        article = article.thumb(jpeg_thumb(&image));
    }
    article
}

/// dev.to serves its images as WebP by default; asks its image proxy for a small JPEG instead.
fn jpeg_thumb(url: &str) -> String {
    const MARK: &str = "/dynamic/image/";
    let Some(at) = url.find(MARK) else {
        return url.to_owned();
    };
    let start = at + MARK.len();
    let Some((params, tail)) = url[start..].split_once('/') else {
        return url.to_owned();
    };
    let mut has_format = false;
    let mut parts: Vec<&str> = params
        .split(',')
        .map(|p| {
            if p.starts_with("width=") {
                "width=320"
            } else if p.starts_with("height=") {
                "height=160"
            } else if p.starts_with("format=") {
                has_format = true;
                "format=jpg"
            } else {
                p
            }
        })
        .collect();
    if !has_format {
        parts.push("format=jpg");
    }
    format!("{}{}/{tail}", &url[..start], parts.join(","))
}
