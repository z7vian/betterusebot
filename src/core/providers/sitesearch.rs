//! Google Site Search (6, 64) through the Knowledge Graph Search API.

use std::fmt::Write as _;

use serde::Deserialize;

use super::{Ctx, Failure, MAX_RESULTS, Request, Response, Site, Step, encode};
use crate::core::answer::{Answer, Article, Content, Post, Preview, escape};

const KEY: &str = "GOOGLE_API_KEY";
const ID_BYTES: usize = 64;

pub struct SiteSearch;

pub static SITE_SEARCH: SiteSearch = SiteSearch;

#[derive(Deserialize)]
struct Page {
    #[serde(rename = "itemListElement", default)]
    items: Vec<Item>,
    error: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct Item {
    result: Entity,
}

#[derive(Deserialize)]
struct Entity {
    #[serde(rename = "@id", default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    url: String,
    image: Option<Image>,
    #[serde(rename = "detailedDescription")]
    detailed: Option<Detailed>,
}

#[derive(Deserialize)]
struct Image {
    #[serde(rename = "contentUrl", default)]
    content_url: String,
}

#[derive(Deserialize)]
struct Detailed {
    #[serde(rename = "articleBody", default)]
    body: String,
    #[serde(default)]
    url: String,
}

fn failure(status: u16) -> Option<Failure> {
    match status {
        200..=299 => None,
        429 => Some(Failure::RateLimited),
        400 | 401 | 403 => Some(Failure::Blocked),
        _ => Some(Failure::Changed),
    }
}

fn id(index: usize, entity: &str) -> String {
    let id = format!("{index} {entity}");
    if id.len() <= ID_BYTES { id } else { index.to_string() }
}

fn article(index: usize, entity: &Entity) -> Article {
    let (body, detail_url) = match &entity.detailed {
        Some(d) => (d.body.as_str(), d.url.as_str()),
        None => ("", ""),
    };
    let link = if detail_url.is_empty() { entity.url.as_str() } else { detail_url };
    let name = escape(&entity.name);
    let mut html = if link.is_empty() {
        format!("<b>{name}</b>")
    } else {
        format!("<b><a href=\"{}\">{name}</a></b>", escape(link))
    };
    let text = if body.is_empty() { entity.description.as_str() } else { body };
    if !text.is_empty() {
        let _ = write!(html, " \n<blockquote expandable>{}</blockquote>", escape(text));
    }
    let preview = if link.is_empty() { Preview::Off } else { Preview::Url(link.to_owned()) };
    let content = Content::Text(Post::new(html).preview(preview));
    let mut article = Article::new(id(index, &entity.id), entity.name.clone(), content);
    if !entity.description.is_empty() {
        article = article.description(entity.description.clone());
    }
    if !link.is_empty() {
        article = article.url(link);
    }
    if let Some(image) = &entity.image
        && !image.content_url.is_empty()
    {
        article = article.thumb(image.content_url.clone());
    }
    article
}

impl Site for SiteSearch {
    fn key(&self) -> Option<&'static str> {
        Some(KEY)
    }

    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let Some(key) = ctx.key else {
            return Step::Fail(Failure::NoKey);
        };
        let url = format!(
            "https://kgsearch.googleapis.com/v1/entities:search?query={}&key={}&limit=10&languages=en",
            encode(ctx.query),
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
        if page.error.is_some() {
            return Step::Fail(Failure::Changed);
        }
        let results: Vec<Article> = page
            .items
            .iter()
            .filter(|item| !item.result.name.is_empty())
            .take(MAX_RESULTS)
            .enumerate()
            .map(|(i, item)| article(i, &item.result))
            .collect();
        let button = format!("Found {} results for '{}' query", results.len(), ctx.query);
        Step::Done(Answer { results, button: Some(button), next_offset: None })
    }
}
