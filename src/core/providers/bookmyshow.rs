//! Book MY Show: movies, shows and events from the site's search endpoint.

use serde::Deserialize;

use super::{Ctx, Failure, MAX_RESULTS, Request, Response, Site, Step, encode};
use crate::core::answer::{Answer, Article, Content, Post, Preview, escape};

pub static BOOKMYSHOW: BookMyShow = BookMyShow;

pub struct BookMyShow;

const MIN_CHARS: usize = 3;

impl Site for BookMyShow {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        if ctx.query.chars().count() < MIN_CHARS {
            let answer = Answer { button: Some(format!("Type at least {MIN_CHARS} characters")), ..Answer::default() };
            return Step::Done(answer);
        }
        let url = format!("https://in.bookmyshow.com/api/v1/search/dynamic?q={}", encode(ctx.query));
        let request = Request::get(url)
            .header("Accept", "application/json")
            .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:128.0) Gecko/20100101 Firefox/128.0");
        Step::Next { request, carry: String::new() }
    }

    fn step(&self, ctx: &Ctx<'_>, _carry: &str, response: &Response) -> Step {
        match parse(ctx.query, response) {
            Ok(answer) => Step::Done(answer),
            Err(failure) => Step::Fail(failure),
        }
    }
}

#[derive(Deserialize)]
struct Search {
    #[serde(default)]
    metadata: Option<Metadata>,
    #[serde(default)]
    data: Option<Data>,
}

#[derive(Deserialize)]
struct Metadata {
    #[serde(rename = "totalHits", default)]
    total_hits: u64,
}

#[derive(Deserialize)]
struct Data {
    #[serde(default)]
    widgets: Option<Widgets>,
}

#[derive(Deserialize)]
struct Widgets {
    #[serde(rename = "search-vi-v2-results", default)]
    results: Option<Widget>,
}

#[derive(Deserialize)]
struct Widget {
    data: WidgetData,
}

#[derive(Deserialize)]
struct WidgetData {
    cards: Cards,
}

#[derive(Deserialize)]
struct Cards {
    data: Vec<Card>,
}

#[derive(Deserialize)]
struct Card {
    data: Item,
}

#[derive(Deserialize)]
struct Item {
    #[serde(default)]
    identifier: String,
    #[serde(rename = "result-title", default)]
    title: String,
    #[serde(rename = "result-context", default)]
    context: String,
    #[serde(rename = "result-language", default)]
    language: String,
    #[serde(rename = "result-poster-url", default)]
    poster: String,
    #[serde(default)]
    cta: Option<Cta>,
}

#[derive(Deserialize)]
struct Cta {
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

fn short(query: &str) -> String {
    query.chars().take(30).collect()
}

fn parse(query: &str, response: &Response) -> Result<Answer, Failure> {
    if let Some(failure) = failure(response.status) {
        return Err(failure);
    }
    let search: Search = serde_json::from_slice(&response.body).map_err(|_| Failure::Changed)?;
    let hits = search.metadata.map(|m| m.total_hits);
    let cards = search.data.and_then(|d| d.widgets).and_then(|w| w.results).map(|w| w.data.cards.data);
    let cards = match (cards, hits) {
        (Some(cards), _) => cards,
        (None, Some(0)) => Vec::new(),
        (None, _) => return Err(Failure::Changed),
    };
    let mut results: Vec<Article> = Vec::new();
    for card in cards {
        let item = card.data;
        let url = item.cta.map(|c| c.url).unwrap_or_default();
        if item.identifier.is_empty() || item.title.is_empty() || !url.starts_with("https://") {
            continue;
        }
        let id = format!("BM {}", item.identifier);
        if id.len() > 64 || results.iter().any(|a| a.id == id) {
            continue;
        }
        let context = item.context.trim().trim_end_matches('|').trim().to_owned();
        let language = item.language.trim().to_owned();
        let description = [context.as_str(), language.as_str()]
            .iter()
            .filter(|part| !part.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" | ");
        let mut html = format!("<b><a href=\"{}\">{}</a></b>", escape(&url), escape(&item.title));
        if !description.is_empty() {
            html.push_str("\n<blockquote expandable>");
            html.push_str(&escape(&context));
            if !context.is_empty() && !language.is_empty() {
                html.push('\n');
            }
            html.push_str(&escape(&language));
            html.push_str("</blockquote>");
        }
        let post = Post::new(html).preview(Preview::Url(url.clone()));
        let mut article = Article::new(id, item.title, Content::Text(post)).url(url);
        if !description.is_empty() {
            article = article.description(description);
        }
        if item.poster.starts_with("https://") {
            article = article.thumb(item.poster);
        }
        results.push(article);
        if results.len() == MAX_RESULTS {
            break;
        }
    }
    let button = if results.is_empty() {
        format!("No results for '{}'", short(query))
    } else {
        format!("Found {} results for '{}' query", results.len(), short(query))
    };
    Ok(Answer { results, button: Some(button), next_offset: None })
}
