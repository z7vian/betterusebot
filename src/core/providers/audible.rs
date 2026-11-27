//! Audible (3/14): the public catalog API, one page of ten books per request.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::Deserialize;

use super::{Ctx, Failure, Request, Response, Site, Step, encode};
use crate::core::answer::{Answer, Article, Content, Post, Preview, escape};

const PAGE_SIZE: usize = 10;
const GROUPS: &str = "contributors,media,product_attrs,rating";
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:128.0) Gecko/20100101 Firefox/128.0";

pub struct Audible;

pub static AUDIBLE: Audible = Audible;

#[derive(Deserialize)]
struct Page {
    products: Vec<Product>,
    #[serde(default)]
    total_results: u64,
}

#[derive(Deserialize)]
struct Product {
    asin: String,
    title: String,
    #[serde(default)]
    authors: Vec<Person>,
    #[serde(default)]
    narrators: Vec<Person>,
    #[serde(default)]
    release_date: Option<String>,
    #[serde(default, rename = "product_images")]
    images: BTreeMap<String, String>,
    #[serde(default)]
    rating: Option<Rating>,
}

#[derive(Deserialize)]
struct Person {
    #[serde(default)]
    asin: Option<String>,
    name: String,
}

#[derive(Deserialize)]
struct Rating {
    #[serde(default)]
    num_reviews: u64,
    #[serde(default)]
    overall_distribution: Option<Distribution>,
}

#[derive(Deserialize)]
struct Distribution {
    #[serde(default)]
    display_average_rating: Option<String>,
    #[serde(default)]
    num_ratings: u64,
}

fn page_number(offset: &str) -> u32 {
    offset.parse().unwrap_or(0)
}

/// `in` has its own store; every other region uses the `.com` one.
fn store(region: &str) -> &'static str {
    if region == "in" { "audible.in" } else { "audible.com" }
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

fn description(product: &Product) -> String {
    let mut text = String::new();
    if let Some(date) = &product.release_date {
        let _ = write!(text, "Release Date: {date}");
    }
    if let Some(line) = rating_line(product) {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&line);
    }
    if !product.authors.is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        let _ = write!(text, "Written by: {}", names(&product.authors));
    }
    text
}

fn names(people: &[Person]) -> String {
    people.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ")
}

fn rating_line(product: &Product) -> Option<String> {
    let rating = product.rating.as_ref()?;
    let distribution = rating.overall_distribution.as_ref()?;
    if distribution.num_ratings == 0 {
        return None;
    }
    let average = distribution.display_average_rating.as_deref()?;
    Some(format!("📊 Rating: {average} / 5 ({} ratings) ({} reviews)", distribution.num_ratings, rating.num_reviews))
}

fn post(product: &Product, store: &str) -> Post {
    let url = format!("https://{store}/pd/{}", product.asin);
    let mut html =
        format!("<b><a href=\"{}\">{}</a></b> \n<blockquote expandable>", escape(&url), escape(&product.title));
    let mut lines: Vec<String> = Vec::new();
    if let Some(date) = &product.release_date {
        lines.push(format!("Release Date: {}", escape(date)));
    }
    if let Some(line) = rating_line(product) {
        lines.push(escape(&line));
    }
    let mut credits = String::new();
    if !product.authors.is_empty() {
        let linked: Vec<String> = product
            .authors
            .iter()
            .map(|a| match &a.asin {
                Some(asin) => {
                    let link = format!("https://{store}/author/{asin}");
                    format!("<a href=\"{}\">{}</a>", escape(&link), escape(&a.name))
                }
                None => escape(&a.name),
            })
            .collect();
        let _ = write!(credits, "Written by: {}", linked.join(", "));
    }
    if !product.narrators.is_empty() {
        if !credits.is_empty() {
            credits.push_str("  ");
        }
        let _ = write!(credits, "Narrated by: {}", escape(&names(&product.narrators)));
    }
    if !credits.is_empty() {
        lines.push(credits);
    }
    html.push_str(&lines.join("\n"));
    html.push_str("</blockquote>");
    Post::new(html).preview(Preview::Url(url))
}

fn answer(page: &Page, ctx: &Ctx<'_>) -> Answer {
    let store = store(ctx.region);
    let current = page_number(ctx.offset);
    let count = page.products.len();
    let results = page
        .products
        .iter()
        .take(PAGE_SIZE)
        .enumerate()
        .map(|(index, product)| {
            let mut article = Article::new(
                format!("{index} {}", product.asin),
                format!("{} ", product.title),
                Content::Text(post(product, store)),
            )
            .url(format!("https://{store}/pd/{}", product.asin));
            let description = description(product);
            if !description.is_empty() {
                article = article.description(description);
            }
            if let Some(image) = product.images.get("500") {
                article = article.thumb(image.clone());
            }
            article
        })
        .collect();
    let seen = (u64::from(current) + 1) * PAGE_SIZE as u64;
    let next_offset = (count == PAGE_SIZE && seen < page.total_results).then(|| (current + 1).to_string());
    Answer { results, button: Some(format!("Found {count} results for '{}' query", ctx.query)), next_offset }
}

impl Site for Audible {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let url = format!(
            "https://api.{}/1.0/catalog/products?keywords={}&num_results={PAGE_SIZE}&page={}&response_groups={GROUPS}",
            store(ctx.region),
            encode(ctx.query),
            page_number(ctx.offset)
        );
        Step::Next {
            request: Request::get(url).header("User-Agent", USER_AGENT).header("Accept", "application/json"),
            carry: String::new(),
        }
    }

    fn step(&self, ctx: &Ctx<'_>, _carry: &str, response: &Response) -> Step {
        if let Some(failure) = failure_of(response.status) {
            return Step::Fail(failure);
        }
        match serde_json::from_slice::<Page>(&response.body) {
            Ok(page) => Step::Done(answer(&page, ctx)),
            Err(_) => Step::Fail(Failure::Changed),
        }
    }
}
