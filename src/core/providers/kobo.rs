//! Kobo (3/33): the search page of the store, read from the JSON the page embeds for its own scripts.

use std::fmt::Write as _;

use serde::Deserialize;

use super::{Ctx, Failure, Request, Response, Site, Step, encode_form, script_json};
use crate::core::answer::{Answer, Article, Content, Post, Preview, escape};

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:128.0) Gecko/20100101 Firefox/128.0";
const MARKER: &str = "__NEXT_DATA__";
const STORES: [&str; 6] = ["us", "ca", "gb", "au", "nz", "in"];

pub struct Kobo;

pub static KOBO: Kobo = Kobo;

#[derive(Deserialize)]
struct Data {
    props: Props,
}

#[derive(Deserialize)]
struct Props {
    #[serde(rename = "pageProps")]
    page_props: PageProps,
}

#[derive(Deserialize)]
struct PageProps {
    #[serde(rename = "searchResultSSR")]
    search: Search,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Search {
    #[serde(default)]
    total_page_count: u64,
    #[serde(default)]
    items: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Entry {
    book: Option<Item>,
    audiobook: Option<Item>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Item {
    title: String,
    #[serde(default)]
    contributor_roles: Vec<Role>,
    slug: String,
    #[serde(default)]
    image_id: Option<String>,
    #[serde(default)]
    rating: Option<f64>,
    #[serde(default)]
    total_rating: u64,
    #[serde(default)]
    price: Option<Price>,
    #[serde(default)]
    publication_date: Option<String>,
    #[serde(default)]
    series_name: Option<String>,
    #[serde(default)]
    series_number: Option<String>,
    #[serde(default)]
    is_free: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Role {
    name: String,
    role: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Price {
    #[serde(default)]
    currency: String,
    #[serde(default)]
    price: f64,
}

fn page_number(offset: &str) -> u32 {
    offset.parse().unwrap_or(0)
}

fn store(region: &str) -> &str {
    if STORES.contains(&region) { region } else { "us" }
}

fn failure_of(status: u16) -> Option<Failure> {
    match status {
        200..=299 => None,
        429 => Some(Failure::RateLimited),
        401 | 403 => Some(Failure::Blocked),
        500.. => Some(Failure::Network),
        _ => Some(Failure::Changed),
    }
}

fn people(item: &Item, role: &str) -> Vec<String> {
    item.contributor_roles.iter().filter(|r| r.role.eq_ignore_ascii_case(role)).map(|r| r.name.clone()).collect()
}

fn lines(item: &Item, audio: bool) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(date) = item.publication_date.as_deref().and_then(|d| d.get(..10)) {
        lines.push(format!("Release Date: {date}"));
    }
    if let Some(rating) = item.rating.filter(|_| item.total_rating > 0) {
        lines.push(format!("📊 Rating: {rating:.1} / 5 ({} ratings)", item.total_rating));
    }
    if let Some(name) = item.series_name.as_deref().filter(|n| !n.is_empty()) {
        let mut line = format!("Series: {name}");
        if let Some(number) = item.series_number.as_deref().filter(|n| !n.is_empty()) {
            let _ = write!(line, " #{number}");
        }
        lines.push(line);
    }
    if item.is_free {
        lines.push("Price: Free".to_owned());
    } else if let Some(price) = &item.price {
        lines.push(format!("Price: {} {:.2}", price.currency, price.price));
    }
    let mut credits = String::new();
    let authors = people(item, "Author");
    if !authors.is_empty() {
        let _ = write!(credits, "Written by: {}", authors.join(", "));
    }
    let narrators = people(item, "Narrator");
    if audio && !narrators.is_empty() {
        if !credits.is_empty() {
            credits.push_str("  ");
        }
        let _ = write!(credits, "Narrated by: {}", narrators.join(", "));
    }
    if !credits.is_empty() {
        lines.push(credits);
    }
    lines
}

fn article(index: usize, item: &Item, audio: bool, store: &str) -> Article {
    let kind = if audio { "audiobook" } else { "ebook" };
    let url = format!("https://www.kobo.com/{store}/en/{kind}/{}", item.slug);
    let lines = lines(item, audio);
    let html = format!(
        "<b><a href=\"{}\">{}</a></b> \n<blockquote expandable>{}</blockquote>",
        escape(&url),
        escape(&item.title),
        escape(&lines.join("\n"))
    );
    let mut article = Article::new(
        format!("{index} {}", item.slug.chars().take(50).collect::<String>()),
        format!("{} ", item.title),
        Content::Text(Post::new(html).preview(Preview::Url(url.clone()))),
    )
    .url(url);
    if !lines.is_empty() {
        article = article.description(lines.join("\n"));
    }
    if let Some(image) = &item.image_id {
        article = article.thumb(format!("https://cdn.kobo.com/book-images/{image}/353/569/90/False/{}.jpg", item.slug));
    }
    article
}

impl Site for Kobo {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let url = format!(
            "https://www.kobo.com/{}/en/search?query={}&pageNumber={}",
            store(ctx.region),
            encode_form(ctx.query),
            page_number(ctx.offset) + 1
        );
        Step::Next {
            request: Request::get(url).header("User-Agent", USER_AGENT).header("Accept", "text/html"),
            carry: String::new(),
        }
    }

    fn step(&self, ctx: &Ctx<'_>, _carry: &str, response: &Response) -> Step {
        if let Some(failure) = failure_of(response.status) {
            return Step::Fail(failure);
        }
        let Some(value) = script_json(&response.text(), MARKER) else {
            return Step::Fail(Failure::Changed);
        };
        let Ok(data) = serde_json::from_value::<Data>(value) else {
            return Step::Fail(Failure::Changed);
        };
        let search = data.props.page_props.search;
        let store = store(ctx.region);
        let results: Vec<Article> = search
            .items
            .iter()
            .filter_map(|entry| match (&entry.book, &entry.audiobook) {
                (Some(item), _) => Some((item, false)),
                (None, Some(item)) => Some((item, true)),
                (None, None) => None,
            })
            .enumerate()
            .map(|(index, (item, audio))| article(index, item, audio, store))
            .collect();
        let current = page_number(ctx.offset);
        let next_offset = (u64::from(current) + 1 < search.total_page_count).then(|| (current + 1).to_string());
        let button = format!("Found {} results for '{}' query", results.len(), ctx.query);
        Step::Done(Answer { results, button: Some(button), next_offset })
    }
}
