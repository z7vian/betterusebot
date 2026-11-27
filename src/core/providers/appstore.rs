//! App Store (6, 76) through the iTunes Search API.

use std::fmt::Write as _;

use serde::Deserialize;

use super::{Ctx, Failure, MAX_RESULTS, Request, Response, Site, Step, encode};
use crate::core::answer::{Answer, Article, Content, Post, Preview, escape};

const LIMIT: usize = 25;
const DESCRIPTION_CHARS: usize = 500;

pub struct AppStore;

pub static APP_STORE: AppStore = AppStore;

#[derive(Deserialize)]
struct Page {
    results: Vec<App>,
}

#[derive(Deserialize)]
struct App {
    #[serde(rename = "trackId", default)]
    id: u64,
    #[serde(rename = "trackName", default)]
    name: String,
    #[serde(rename = "sellerName", default)]
    seller: String,
    #[serde(rename = "artistName", default)]
    artist: String,
    #[serde(rename = "trackViewUrl", default)]
    url: String,
    #[serde(rename = "artworkUrl100", default)]
    icon: String,
    #[serde(rename = "averageUserRating")]
    rating: Option<f64>,
    #[serde(rename = "userRatingCount")]
    rating_count: Option<u64>,
    #[serde(rename = "formattedPrice", default)]
    price: String,
    #[serde(rename = "primaryGenreName", default)]
    genre: String,
    #[serde(default)]
    description: String,
}

fn failure(status: u16) -> Option<Failure> {
    match status {
        200..=299 => None,
        429 => Some(Failure::RateLimited),
        401 | 403 => Some(Failure::Blocked),
        _ => Some(Failure::Changed),
    }
}

fn truncate(text: &str, chars: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= chars {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(chars).collect();
    cut.push('…');
    cut
}

fn article(app: &App) -> Article {
    let link = app.url.split('?').next().unwrap_or(&app.url);
    let developer = if app.seller.is_empty() { app.artist.as_str() } else { app.seller.as_str() };
    let mut facts: Vec<String> = Vec::new();
    if !developer.is_empty() {
        facts.push(developer.to_owned());
    }
    if let Some(rating) = app.rating {
        match app.rating_count {
            Some(count) => facts.push(format!("★ {rating:.1} ({count})")),
            None => facts.push(format!("★ {rating:.1}")),
        }
    }
    if !app.price.is_empty() {
        facts.push(app.price.clone());
    }
    if !app.genre.is_empty() {
        facts.push(app.genre.clone());
    }
    let facts = facts.join(" · ");

    let mut html = format!("<b><a href=\"{}\">{}</a></b>", escape(link), escape(&app.name));
    let mut quote = escape(&facts);
    let about = truncate(&app.description, DESCRIPTION_CHARS);
    if !about.is_empty() {
        if !quote.is_empty() {
            quote.push_str("\n\n");
        }
        quote.push_str(&escape(&about));
    }
    if !quote.is_empty() {
        let _ = write!(html, " \n<blockquote expandable>{quote}</blockquote>");
    }

    let post = Post::new(html).preview(Preview::Auto);
    let mut article = Article::new(app.id.to_string(), app.name.clone(), Content::Text(post)).url(link);
    if !facts.is_empty() {
        article = article.description(facts);
    }
    if !app.icon.is_empty() {
        article = article.thumb(app.icon.clone());
    }
    article
}

impl Site for AppStore {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let url = format!(
            "https://itunes.apple.com/search?term={}&entity=software&country={}&limit={LIMIT}",
            encode(ctx.query),
            encode(ctx.region),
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
        let results: Vec<Article> = page
            .results
            .iter()
            .filter(|app| app.id != 0 && !app.name.is_empty() && app.url.starts_with("https://"))
            .take(MAX_RESULTS)
            .map(article)
            .collect();
        let button = format!("Found {} results for '{}' query", results.len(), ctx.query);
        Step::Done(Answer { results, button: Some(button), next_offset: None })
    }
}
