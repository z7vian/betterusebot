//! SONY LIV: shows and movies from the app search API, queried with the bot's store region.

use serde::Deserialize;
use serde_json::Value;

use super::{Ctx, Failure, MAX_RESULTS, Request, Response, Site, Step, encode};
use crate::core::answer::{Answer, Article, Content, Post, Preview, escape};

pub static SONYLIV: SonyLiv = SonyLiv;

pub struct SonyLiv;

const PAGE: u32 = 10;
const USER_AGENT: &str = "curl/8.5.0";

impl Site for SonyLiv {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let from = ctx.offset.parse::<u32>().unwrap_or(0);
        let country = if ctx.region.len() == 2 && ctx.region.bytes().all(|b| b.is_ascii_alphabetic()) {
            ctx.region.to_ascii_uppercase()
        } else {
            "IN".to_owned()
        };
        let url = format!(
            "https://apiv2.sonyliv.com/AGL/4.8/A/ENG/WEB/{country}/ALL/TRAY/SEARCH?query={}&from={from}&to={}\
             &app_version=3.6.88&kids_safe=false&filter_tabs=All",
            encode(ctx.query),
            from + PAGE - 1
        );
        let request = Request::get(url).header("User-Agent", USER_AGENT);
        Step::Next { request, carry: from.to_string() }
    }

    fn step(&self, ctx: &Ctx<'_>, carry: &str, response: &Response) -> Step {
        let from = carry.parse::<u32>().unwrap_or(0);
        match parse(ctx.query, from, response) {
            Ok(answer) => Step::Done(answer),
            Err(failure) => Step::Fail(failure),
        }
    }
}

#[derive(Deserialize)]
struct Search {
    #[serde(rename = "resultObj")]
    result: ResultObj,
}

#[derive(Deserialize)]
struct ResultObj {
    #[serde(default)]
    total: u64,
    #[serde(default)]
    containers: Vec<Outer>,
}

#[derive(Deserialize)]
struct Outer {
    #[serde(default)]
    containers: Vec<Tab>,
}

#[derive(Deserialize)]
struct Tab {
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    #[serde(default)]
    id: Value,
    #[serde(default)]
    metadata: Metadata,
}

#[derive(Deserialize, Default)]
struct Metadata {
    #[serde(default)]
    title: String,
    #[serde(rename = "objectSubtype", default)]
    subtype: String,
    #[serde(default)]
    year: Value,
    #[serde(rename = "shortDescription", default)]
    summary: String,
    #[serde(default)]
    genres: Vec<String>,
    #[serde(rename = "pcVodLabel", default)]
    rating: String,
    #[serde(rename = "emfAttributes", default)]
    images: Images,
}

#[derive(Deserialize, Default)]
struct Images {
    #[serde(default)]
    portrait_thumb: String,
    #[serde(default)]
    landscape_thumb: String,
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

fn slug(title: &str) -> String {
    let mut out = String::new();
    for word in title.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()) {
        if !out.is_empty() {
            out.push('-');
        }
        out.push_str(&word.to_ascii_lowercase());
    }
    out
}

fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn parse(query: &str, from: u32, response: &Response) -> Result<Answer, Failure> {
    if let Some(failure) = failure(response.status) {
        return Err(failure);
    }
    let search: Search = serde_json::from_slice(&response.body).map_err(|_| Failure::Changed)?;
    let total = search.result.total;
    let assets = search.result.containers.into_iter().flat_map(|o| o.containers).flat_map(|t| t.assets);
    let mut results: Vec<Article> = Vec::new();
    for asset in assets {
        let Some(number) = text(&asset.id).filter(|n| n.bytes().all(|b| b.is_ascii_digit())) else { continue };
        let meta = asset.metadata;
        if meta.title.is_empty() {
            continue;
        }
        let id = format!("SL {number}");
        if results.iter().any(|a| a.id == id) {
            continue;
        }
        let kind = if meta.subtype == "MOVIE" { "movies" } else { "shows" };
        let url = format!("https://www.sonyliv.com/{kind}/{}-{number}", slug(&meta.title));
        let mut facts: Vec<String> = Vec::new();
        if let Some(year) = text(&meta.year) {
            facts.push(year);
        }
        if !meta.genres.is_empty() {
            facts.push(meta.genres.join(", "));
        }
        if !meta.rating.is_empty() {
            facts.push(meta.rating.clone());
        }
        let facts = facts.join(" | ");
        let mut html = format!("<b><a href=\"{}\">{}</a></b>", escape(&url), escape(&meta.title));
        if !meta.summary.is_empty() || !facts.is_empty() {
            html.push_str("\n<blockquote expandable>");
            html.push_str(&escape(&meta.summary));
            if !meta.summary.is_empty() && !facts.is_empty() {
                html.push('\n');
            }
            html.push_str(&escape(&facts));
            html.push_str("</blockquote>");
        }
        let post = Post::new(html).preview(Preview::Url(url.clone()));
        let mut article = Article::new(id, meta.title, Content::Text(post)).url(url);
        if !facts.is_empty() {
            article = article.description(facts);
        }
        let thumb = if meta.images.portrait_thumb.is_empty() {
            meta.images.landscape_thumb
        } else {
            meta.images.portrait_thumb
        };
        if thumb.starts_with("https://") {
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
        format!("Found {} / {total} results for '{}' query", results.len(), short(query))
    };
    let next = u64::from(from) + u64::from(PAGE);
    let next_offset = (next < total && !results.is_empty()).then(|| next.to_string());
    Ok(Answer { results, button: Some(button), next_offset })
}
