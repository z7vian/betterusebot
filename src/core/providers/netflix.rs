//! `NetFlix`: titles that have a Netflix page, found through Wikidata's Netflix ID property.

use serde::Deserialize;

use super::{Ctx, Failure, MAX_RESULTS, Request, Response, Site, Step, encode};
use crate::core::answer::{Answer, Article, Content, Post, Preview, escape};

pub static NETFLIX: Netflix = Netflix;

pub struct Netflix;

const PAGE: u32 = 10;
const PAGE_LEN: usize = 10;
const ENDPOINT: &str = "https://query.wikidata.org/sparql";
const USER_AGENT: &str = concat!("betterusebot/", env!("CARGO_PKG_VERSION"), " (", env!("CARGO_PKG_REPOSITORY"), ")");

impl Site for Netflix {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let offset = ctx.offset.parse::<u32>().unwrap_or(0);
        Step::Next { request: request(ctx.query, offset), carry: offset.to_string() }
    }

    fn step(&self, ctx: &Ctx<'_>, carry: &str, response: &Response) -> Step {
        let offset = carry.parse::<u32>().unwrap_or(0);
        match parse(ctx.query, offset, response) {
            Ok(answer) => Step::Done(answer),
            Err(failure) => Step::Fail(failure),
        }
    }
}

fn literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

fn request(query: &str, offset: u32) -> Request {
    let search = literal(&format!("{query} haswbstatement:P1874"));
    let sparql = format!(
        "SELECT ?item ?itemLabel ?itemDescription ?netflix ?imdb (YEAR(MIN(?date)) AS ?year) WHERE {{ \
         SERVICE wikibase:mwapi {{ \
         bd:serviceParam wikibase:endpoint \"www.wikidata.org\"; wikibase:api \"Search\"; \
         mwapi:srsearch \"{search}\"; mwapi:srlimit \"{PAGE}\"; mwapi:sroffset \"{offset}\". \
         ?item wikibase:apiOutputItem mwapi:title. \
         ?ordinal wikibase:apiOrdinal true. }} \
         ?item wdt:P1874 ?netflix. \
         OPTIONAL {{ ?item wdt:P345 ?imdb. }} \
         OPTIONAL {{ ?item wdt:P577 ?date. }} \
         SERVICE wikibase:label {{ bd:serviceParam wikibase:language \"en\". }} \
         }} GROUP BY ?item ?itemLabel ?itemDescription ?netflix ?imdb ?ordinal ORDER BY ?ordinal"
    );
    Request::get(format!("{ENDPOINT}?format=json&query={}", encode(&sparql)))
        .header("Accept", "application/sparql-results+json")
        .header("User-Agent", USER_AGENT)
}

#[derive(Deserialize)]
struct Sparql {
    results: Results,
}

#[derive(Deserialize)]
struct Results {
    bindings: Vec<Binding>,
}

#[derive(Deserialize)]
struct Cell {
    value: String,
}

#[derive(Deserialize)]
struct Binding {
    #[serde(rename = "itemLabel", default)]
    label: Option<Cell>,
    #[serde(rename = "itemDescription", default)]
    description: Option<Cell>,
    netflix: Option<Cell>,
    #[serde(default)]
    imdb: Option<Cell>,
    #[serde(default)]
    year: Option<Cell>,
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

fn parse(query: &str, offset: u32, response: &Response) -> Result<Answer, Failure> {
    if let Some(failure) = failure(response.status) {
        return Err(failure);
    }
    let sparql: Sparql = serde_json::from_slice(&response.body).map_err(|_| Failure::Changed)?;
    let full_page = sparql.results.bindings.len() >= PAGE_LEN;
    let mut results: Vec<Article> = Vec::new();
    for binding in sparql.results.bindings {
        let Some(netflix) = binding.netflix.map(|c| c.value) else { continue };
        if netflix.is_empty() || !netflix.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let id = format!("NF {netflix}");
        if results.iter().any(|a| a.id == id) {
            continue;
        }
        let label = binding.label.map(|c| c.value).unwrap_or_default();
        // Wikidata falls back to the item id when a title has no English label.
        if label.strip_prefix('Q').is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit())) {
            continue;
        }
        let title = match binding.year {
            Some(year) if !year.value.is_empty() => format!("{label} {}", year.value),
            _ => label,
        };
        if title.is_empty() {
            continue;
        }
        let url = format!("https://www.netflix.com/title/{netflix}");
        let description = binding.description.map(|c| c.value).filter(|d| !d.is_empty());
        let imdb = binding.imdb.map(|c| c.value).filter(|i| !i.is_empty());
        let mut details: Vec<String> = Vec::new();
        if let Some(description) = &description {
            details.push(escape(description));
        }
        if let Some(imdb) = &imdb {
            details.push(format!("IMDb: <a href=\"https://www.imdb.com/title/{0}/\">{0}</a>", escape(imdb)));
        }
        let mut html = format!("<b><a href=\"{}\">{}</a></b>", escape(&url), escape(&title));
        if !details.is_empty() {
            html.push_str("\n<blockquote expandable>");
            html.push_str(&details.join("\n"));
            html.push_str("</blockquote>");
        }
        let post = Post::new(html).preview(Preview::Url(url.clone()));
        let mut article = Article::new(id, title, Content::Text(post)).url(url);
        if let Some(description) = description {
            article = article.description(description);
        }
        results.push(article);
        if results.len() == MAX_RESULTS {
            break;
        }
    }
    let button = if results.is_empty() && offset == 0 {
        format!("No results for '{}'", short(query))
    } else {
        format!("Found {} results for '{}' query", results.len(), short(query))
    };
    let next_offset = (full_page && !results.is_empty()).then(|| (offset + PAGE).to_string());
    Ok(Answer { results, button: Some(button), next_offset })
}

fn short(query: &str) -> String {
    query.chars().take(30).collect()
}
