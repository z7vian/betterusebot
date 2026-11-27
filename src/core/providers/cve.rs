//! CVE Search: vulnerability records from search.cve.org, with cve.circl.lu as the fallback when the official search
//! refuses or changes.

use serde::Deserialize;
use serde_json::json;

use super::{Ctx, Failure, Request, Response, Site, Step, encode};
use crate::core::answer::{Answer, Article, Content, escape};
use crate::core::screen::Button;

const PAGE: u64 = 10;
/// The official search does not page past this many results.
const WINDOW: u64 = 10_000;
const REFERENCES_MAX: usize = 99;
const SEARCH_URL: &str = "https://search.cve.org/webSearch";
const CARRY_FALLBACK: &str = "circl";

pub struct Cve;

pub static CVE: Cve = Cve;

impl Site for Cve {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        Step::Next { request: official_request(ctx.query, from(ctx)), carry: String::new() }
    }

    fn step(&self, ctx: &Ctx<'_>, carry: &str, response: &Response) -> Step {
        let from = from(ctx);
        if carry == CARRY_FALLBACK {
            return match fallback_page(ctx.query, from, response) {
                Ok(answer) => Step::Done(answer),
                Err(failure) => Step::Fail(failure),
            };
        }
        match official_page(ctx.query, from, response) {
            Ok(answer) => Step::Done(answer),
            Err(Failure::Changed | Failure::Blocked) => {
                Step::Next { request: fallback_request(ctx.query, from), carry: CARRY_FALLBACK.to_owned() }
            }
            Err(failure) => Step::Fail(failure),
        }
    }
}

fn from(ctx: &Ctx<'_>) -> u64 {
    ctx.offset.parse::<u64>().unwrap_or(0).min(WINDOW - PAGE)
}

/// Escapes the characters the official search treats as query syntax, so the text is searched literally.
fn escape_query(query: &str) -> String {
    let mut out = String::with_capacity(query.len() + 8);
    for c in query.chars() {
        if "+-=&|><!(){}[]^\"~*?:\\/".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn official_request(query: &str, from: u64) -> Request {
    let body = json!({
        "query": escape_query(query),
        "from": from,
        "size": PAGE,
        "sort": {"property": "cveId", "order": "desc"},
    });
    Request::post(SEARCH_URL, body.to_string())
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .keep(60)
}

fn fallback_request(query: &str, from: u64) -> Request {
    let url = format!(
        "https://cve.circl.lu/api/vulnerability/?query={}&per_page={PAGE}&page={}&source=cvelistv5",
        encode(query),
        from / PAGE + 1
    );
    Request::get(url).header("Accept", "application/json").keep(60)
}

fn check(status: u16) -> Result<(), Failure> {
    match status {
        200..=299 => Ok(()),
        429 => Err(Failure::RateLimited),
        401 | 403 => Err(Failure::Blocked),
        _ => Err(Failure::Changed),
    }
}

#[derive(Deserialize)]
struct WebReply {
    #[serde(rename = "searchMetadata")]
    meta: WebMeta,
    #[serde(rename = "resultsTotal", default)]
    total: u64,
    #[serde(default)]
    data: Vec<Hit>,
}

#[derive(Deserialize)]
struct WebMeta {
    #[serde(rename = "searchStatus")]
    status: String,
}

#[derive(Deserialize)]
struct Hit {
    #[serde(rename = "_source")]
    source: Record,
}

#[derive(Deserialize)]
struct Record {
    #[serde(rename = "cveMetadata")]
    meta: CveMeta,
    #[serde(default)]
    containers: Containers,
}

#[derive(Deserialize)]
struct CveMeta {
    #[serde(rename = "cveId")]
    id: String,
}

#[derive(Default, Deserialize)]
struct Containers {
    #[serde(default)]
    cna: Cna,
}

#[derive(Default, Deserialize)]
struct Cna {
    title: Option<String>,
    #[serde(default)]
    descriptions: Vec<Described>,
    #[serde(default)]
    references: Vec<Reference>,
}

#[derive(Deserialize)]
struct Described {
    #[serde(default)]
    lang: String,
    #[serde(default)]
    value: String,
}

#[derive(Deserialize)]
struct Reference {
    #[serde(default)]
    url: String,
}

fn official_page(query: &str, from: u64, response: &Response) -> Result<Answer, Failure> {
    check(response.status)?;
    let reply: WebReply = serde_json::from_slice(&response.body).map_err(|_| Failure::Changed)?;
    if reply.meta.status != "ok" {
        return Err(Failure::Changed);
    }
    let more = from + PAGE < reply.total.min(WINDOW);
    let records: Vec<Record> = reply.data.into_iter().map(|hit| hit.source).collect();
    let shown = from + records.len() as u64;
    let button = format!("Displaying {shown} / {} results for '{}'", reply.total, short(query));
    Ok(answer(records, from, more, button))
}

fn fallback_page(query: &str, from: u64, response: &Response) -> Result<Answer, Failure> {
    check(response.status)?;
    let records: Vec<Record> = serde_json::from_slice(&response.body).map_err(|_| Failure::Changed)?;
    let more = records.len() as u64 == PAGE && from + PAGE < WINDOW;
    let shown = from + records.len() as u64;
    let button = format!("Displaying {shown} results for '{}'", short(query));
    Ok(answer(records, from, more, button))
}

fn answer(records: Vec<Record>, from: u64, more: bool, button: String) -> Answer {
    let results = records.into_iter().enumerate().map(|(i, record)| article(from, i, record)).collect();
    Answer { results, button: Some(button), next_offset: more.then(|| (from + PAGE).to_string()) }
}

fn article(from: u64, index: usize, record: Record) -> Article {
    let id = record.meta.id;
    let cna = record.containers.cna;
    let title = cna.title.filter(|t| !t.trim().is_empty()).unwrap_or_else(|| id.clone());
    let description = cna
        .descriptions
        .iter()
        .find(|d| d.lang.starts_with("en") && !d.value.trim().is_empty())
        .map_or_else(|| "No description".to_owned(), |d| d.value.trim().to_owned());
    let url = format!("https://www.cve.org/CVERecord?id={}", encode(&id));
    let card = format!(
        "<h1>🚨 <a href=\"{}\">{}</a></h1><h3>Description</h3><p>{}</p>",
        escape(&url),
        escape(&title),
        escape(&cut(&description, 3000, 3000))
    );
    let links: Vec<Button> = cna
        .references
        .iter()
        .map(|r| r.url.trim())
        .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
        .take(REFERENCES_MAX)
        .enumerate()
        .map(|(n, u)| Button::url(format!("🔗 Reference {}", n + 1), u))
        .collect();
    let rows = links.chunks(3).map(<[Button]>::to_vec).collect();
    let flat_description = description.split_whitespace().collect::<Vec<_>>().join(" ");
    Article::new(format!("{from} {index} {id}"), cut(&title, 64, 56), Content::Rich { source: card, markdown: false })
        .description(cut(&flat_description, 125, 112))
        .url(url)
        .rows(rows)
}

/// `text` as is when it has at most `trigger` characters, else cut back to a word end near `target` with `…`.
fn cut(text: &str, trigger: usize, target: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= trigger {
        return text.to_owned();
    }
    let head: String = text.chars().take(target).collect();
    let mid_word = text.chars().nth(target).is_some_and(|c| !c.is_whitespace());
    let head = match head.rfind(' ') {
        Some(i) if mid_word && i > target / 2 => &head[..i],
        _ => head.as_str(),
    };
    format!("{}…", head.trim_end_matches([' ', ',', ';', ':', '.', '-']))
}

/// The query as far as the button text (at most 64 characters) can hold it.
fn short(query: &str) -> String {
    let mut text: String = query.chars().take(24).collect();
    if query.chars().count() > 24 {
        text.push('…');
    }
    text
}
