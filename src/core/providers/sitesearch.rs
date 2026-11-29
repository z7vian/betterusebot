//! Google Site Search (6, 64). With a key: the Knowledge Graph Search API. Without one: Bing's web results page,
//! because Google and Startpage answer scripted searches with a captcha.

use std::fmt::Write as _;

use serde::Deserialize;

use super::botapi::{plain, unescape};
use super::{Ctx, Failure, MAX_RESULTS, Request, Response, Site, Step, encode};
use crate::core::answer::{Answer, Article, Content, Post, Preview, escape};
use crate::core::utilities::base64_decode;

const KEY: &str = "GOOGLE_API_KEY";
const ID_BYTES: usize = 64;
const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const KEEP_SECS: u32 = 300;
const RESULT: &str = "<li class=\"b_algo\"";

pub struct SiteSearch;

pub static SITE_SEARCH: SiteSearch = SiteSearch;

/// Site Search without a key: the web results of `bing.com/search`.
pub struct SiteSearchWeb;

pub static SITE_SEARCH_WEB: SiteSearchWeb = SiteSearchWeb;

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

/// `<b><a href=LINK>NAME</a></b>` and `text` in an expandable quote, with a preview of the link.
fn post(name: &str, link: &str, text: &str) -> Content {
    let name = escape(name);
    let mut html = if link.is_empty() {
        format!("<b>{name}</b>")
    } else {
        format!("<b><a href=\"{}\">{name}</a></b>", escape(link))
    };
    if !text.is_empty() {
        let _ = write!(html, " \n<blockquote expandable>{}</blockquote>", escape(text));
    }
    let preview = if link.is_empty() { Preview::Off } else { Preview::Url(link.to_owned()) };
    Content::Text(Post::new(html).preview(preview))
}

fn article(index: usize, entity: &Entity) -> Article {
    let (body, detail_url) = match &entity.detailed {
        Some(d) => (d.body.as_str(), d.url.as_str()),
        None => ("", ""),
    };
    let link = if detail_url.is_empty() { entity.url.as_str() } else { detail_url };
    let text = if body.is_empty() { entity.description.as_str() } else { body };
    let mut article = Article::new(id(index, &entity.id), entity.name.clone(), post(&entity.name, link, text));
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

/// Whether `html` is Bing's bot check (a Cloudflare Turnstile page) instead of the page asked for.
pub(super) fn bing_challenge(html: &str) -> bool {
    html.contains("challenges.cloudflare.com/turnstile") || html.contains("bing.com/challenge/verify")
}

/// The value of the double-quoted attribute `name` in the HTML tag `tag`, entities still encoded.
pub(super) fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag;
    loop {
        let at = rest.find(name)?;
        let before = rest[..at].chars().next_back();
        rest = &rest[at + name.len()..];
        if !before.is_some_and(char::is_whitespace) {
            continue;
        }
        if let Some(value) = rest.strip_prefix("=\"") {
            return value.find('"').map(|end| &value[..end]);
        }
    }
}

/// The page a Bing result link leads to: `/ck/a` click links carry it as base64url after `u=a1`.
fn target(href: &str) -> Option<String> {
    let link = if href.contains("bing.com/ck/a?") {
        let encoded = href.split('&').find_map(|pair| pair.strip_prefix("u=a1"))?;
        String::from_utf8(base64_decode(encoded, true)?).ok()?
    } else {
        href.to_owned()
    };
    (link.starts_with("https://") || link.starts_with("http://")).then_some(link)
}

/// One web result of the page: the `<li class="b_algo">` element after its opening `<li`.
fn hit(index: usize, block: &str) -> Option<Article> {
    let heading = &block[block.find("<h2")?..];
    let anchor = &heading[heading.find("<a ")?..];
    let open = anchor.find('>')?;
    let link = target(&unescape(attribute(&anchor[..open], "href")?))?;
    let inner = &anchor[open + 1..];
    let title = plain(&inner[..inner.find("</a>")?]);
    if title.is_empty() {
        return None;
    }
    let snippet = block.find("class=\"b_caption\"").and_then(|at| {
        let caption = &block[at..];
        let body = &caption[caption.find("<p")?..];
        let body = &body[body.find('>')? + 1..];
        let body = &body[..body.find("</p>").unwrap_or(body.len())];
        let more = body.find("<a class=\"b_algoReadMore\"").unwrap_or(body.len());
        Some(plain(&body[..more]))
    });
    let snippet = snippet.unwrap_or_default();
    let content = post(&title, &link, &snippet);
    let mut article = Article::new(id(index, &link), title, content).url(link);
    if !snippet.is_empty() {
        article = article.description(snippet);
    }
    Some(article)
}

/// The web results of a Bing results page; `None` when the page has no results list.
fn hits(html: &str) -> Option<Vec<Article>> {
    let list = &html[html.find("id=\"b_results\"")?..];
    let mut results = Vec::new();
    let mut rest = list;
    while results.len() < MAX_RESULTS {
        let Some(at) = rest.find(RESULT) else {
            break;
        };
        let block = &rest[at + RESULT.len()..];
        let end = block.find(RESULT).or_else(|| block.find("</ol>")).unwrap_or(block.len());
        if let Some(article) = hit(results.len(), &block[..end]) {
            results.push(article);
        }
        rest = &block[end..];
    }
    Some(results)
}

impl Site for SiteSearch {
    fn key(&self) -> Option<&'static str> {
        Some(KEY)
    }

    fn fallback(&self) -> Option<&'static dyn Site> {
        Some(&SITE_SEARCH_WEB)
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

impl Site for SiteSearchWeb {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let url = format!("https://www.bing.com/search?q={}&setlang=en", encode(ctx.query));
        let request = Request::get(url)
            .header("User-Agent", USER_AGENT)
            .header("Accept", "text/html")
            .header("Accept-Language", "en")
            .keep(KEEP_SECS);
        Step::Next { request, carry: String::new() }
    }

    fn step(&self, ctx: &Ctx<'_>, _carry: &str, response: &Response) -> Step {
        if let Some(failure) = failure(response.status) {
            return Step::Fail(failure);
        }
        let html = response.text();
        if bing_challenge(&html) {
            return Step::Fail(Failure::Blocked);
        }
        let Some(results) = hits(&html) else {
            return Step::Fail(Failure::Changed);
        };
        let button = format!("Found {} results for '{}' query", results.len(), ctx.query);
        Step::Done(Answer { results, button: Some(button), next_offset: None })
    }
}
