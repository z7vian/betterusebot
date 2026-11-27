//! Google Play search: Play Movies & TV (2/29), Play Books (3/30) and Play Store (6/28) all read the store's search
//! page. The page carries its results in the `ds:4` data blob as positional arrays; one parser reads all three kinds.

use serde_json::Value;

use super::{Ctx, Failure, MAX_RESULTS, Request, Response, Site, Step, encode, encode_form, script_json};
use crate::core::answer::{Answer, Article, Content, Post, Preview, escape};

const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// Where the results blob starts in the page.
const BLOB: &str = "AF_initDataCallback({key: 'ds:4'";

/// Longest result id Telegram accepts, in bytes.
const MAX_ID: usize = 64;

/// Characters of a book title shown in the result list.
const BOOK_TITLE: usize = 49;

/// Apps shown per answer.
const APPS: usize = 20;

#[derive(Clone, Copy, Debug)]
enum Kind {
    Movies,
    Books,
    Apps,
}

impl Kind {
    /// The search page's `c` parameter.
    fn param(self) -> &'static str {
        match self {
            Kind::Movies => "movies",
            Kind::Books => "books",
            Kind::Apps => "apps",
        }
    }

    fn prefix(self) -> &'static str {
        match self {
            Kind::Movies => "GPM",
            Kind::Books => "GPB",
            Kind::Apps => "GPS",
        }
    }

    fn limit(self) -> usize {
        match self {
            Kind::Movies | Kind::Books => MAX_RESULTS,
            Kind::Apps => APPS,
        }
    }
}

/// One Google Play search provider.
pub struct Play {
    kind: Kind,
}

pub static MOVIES: Play = Play { kind: Kind::Movies };
pub static BOOKS: Play = Play { kind: Kind::Books };
pub static STORE: Play = Play { kind: Kind::Apps };

impl Site for Play {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let url = format!(
            "https://play.google.com/store/search?q={}&c={}&hl=en&gl={}",
            encode_form(ctx.query),
            self.kind.param(),
            encode(&ctx.region.to_ascii_uppercase())
        );
        let request = Request::get(url).header("User-Agent", USER_AGENT).header("Accept-Language", "en");
        Step::Next { request, carry: String::new() }
    }

    fn step(&self, ctx: &Ctx<'_>, _carry: &str, response: &Response) -> Step {
        match response.status {
            200..=299 => {}
            429 => return Step::Fail(Failure::RateLimited),
            401 | 403 => return Step::Fail(Failure::Blocked),
            500..=599 => return Step::Fail(Failure::Network),
            _ => return Step::Fail(Failure::Changed),
        }
        let html = response.text();
        match cards(&html) {
            Some(cards) => Step::Done(answer(self.kind, ctx.query, &cards)),
            None if html.contains("unusual traffic") => Step::Fail(Failure::Blocked),
            None => Step::Fail(Failure::Changed),
        }
    }
}

/// One search result, as read from the blob.
#[derive(Debug)]
struct Card {
    id: String,
    title: String,
    /// Page path from the site root, such as `/store/apps/details?id=…`.
    path: String,
    icon: Option<String>,
    /// Average rating as shown, such as `4.5`.
    rating: Option<String>,
    /// App developer or book author.
    developer: Option<String>,
    installs: Option<String>,
    price: Option<String>,
    /// The price before a discount.
    was: Option<String>,
}

fn at<'a>(value: &'a Value, path: &[usize]) -> Option<&'a Value> {
    path.iter().try_fold(value, |value, &index| value.get(index))
}

fn text(value: &Value, path: &[usize]) -> Option<String> {
    at(value, path)?.as_str().filter(|text| !text.is_empty()).map(str::to_owned)
}

/// A result in a list: movies and books sit at `section[21][0][i]`, apps at `section[22][0][i][0]`.
fn card(item: &Value) -> Option<Card> {
    Some(Card {
        id: text(item, &[0, 0])?,
        title: text(item, &[3])?,
        path: text(item, &[10, 4, 2])?,
        icon: text(item, &[1, 3, 2]),
        rating: text(item, &[4, 0]),
        developer: text(item, &[14]),
        installs: text(item, &[15]),
        price: text(item, &[8, 1, 0, 2]),
        was: text(item, &[8, 1, 1, 2]),
    })
}

/// The large card above the app list when the query names one app exactly (`section[23]`).
fn featured(top: &Value) -> Option<Card> {
    let path = text(top, &[17, 0, 0, 4, 2])?;
    let id = path.split_once("?id=")?.1.split('&').next().filter(|id| !id.is_empty())?.to_owned();
    Some(Card {
        id,
        title: text(top, &[16, 2, 0, 0])?,
        path,
        icon: text(top, &[16, 2, 95, 0, 3, 2]),
        rating: text(top, &[16, 2, 51, 0, 0]),
        developer: text(top, &[16, 2, 68, 0]),
        installs: text(top, &[16, 2, 13, 0]),
        price: None,
        was: None,
    })
}

/// Every result on the page in page order; `None` when the page no longer has the expected shape.
fn cards(html: &str) -> Option<Vec<Card>> {
    let data = script_json(&html[html.find(BLOB)?..], "data:")?;
    let sections = match at(&data, &[0, 1])? {
        Value::Array(sections) => sections,
        Value::Null => return Some(Vec::new()),
        _ => return None,
    };
    let mut cards = Vec::new();
    let mut known = false;
    let mut listed = 0;
    for section in sections {
        if let Some(top) = section.get(23).filter(|top| !top.is_null()) {
            known = true;
            listed += 1;
            cards.extend(featured(top));
        }
        if let Some(Value::Array(apps)) = at(section, &[22, 0]) {
            known = true;
            listed += apps.len();
            cards.extend(apps.iter().filter_map(|app| app.get(0)).filter_map(card));
        }
        if let Some(Value::Array(items)) = at(section, &[21, 0]) {
            known = true;
            listed += items.len();
            cards.extend(items.iter().filter_map(card));
        }
        // "No results" with suggestions instead.
        known |= section.get(25).is_some_and(|empty| !empty.is_null());
    }
    (known && (listed == 0 || !cards.is_empty())).then_some(cards)
}

fn answer(kind: Kind, query: &str, cards: &[Card]) -> Answer {
    let results: Vec<Article> =
        cards.iter().take(kind.limit()).enumerate().map(|(index, card)| article(kind, index, card)).collect();
    Answer { button: Some(format!("Found {} results for '{query}' query", results.len())), results, next_offset: None }
}

fn article(kind: Kind, index: usize, card: &Card) -> Article {
    let url = format!("https://play.google.com{}", card.path);
    let full = match (kind, &card.developer) {
        (Kind::Apps, Some(developer)) => format!("{} {developer}", card.title),
        _ => card.title.clone(),
    };
    let title = match kind {
        Kind::Books => cut(&full, BOOK_TITLE),
        Kind::Movies | Kind::Apps => full.clone(),
    };
    let description = describe(kind, card);
    let mut html = format!("<b><a href=\"{}\">{}</a></b>", escape(&url), escape(&full));
    if !description.is_empty() {
        html.push_str(" \n<blockquote expandable>");
        html.push_str(&escape(&description));
        html.push_str("</blockquote>");
    }
    let post = Post::new(html).preview(Preview::Url(url.clone()));
    let mut article = Article::new(result_id(kind, index, &card.id), title, Content::Text(post)).url(url);
    if !description.is_empty() {
        article = article.description(description);
    }
    if let Some(icon) = &card.icon {
        article = article.thumb(thumb(icon));
    }
    article
}

/// Apps: rating, installs and developer. Movies: the rating. Books: the rating and the price.
fn describe(kind: Kind, card: &Card) -> String {
    let mut parts = Vec::new();
    match kind {
        Kind::Apps => {
            if let Some(rating) = &card.rating {
                parts.push(format!("{rating}★"));
            }
            if let Some(installs) = &card.installs {
                parts.push(format!("({installs})"));
            }
            if let Some(developer) = &card.developer {
                parts.push(developer.clone());
            }
        }
        Kind::Movies | Kind::Books => {
            if let Some(rating) = &card.rating {
                parts.push(format!("{rating}★ (Rated {rating} stars out of five stars)"));
            }
            if let Kind::Books = kind {
                match (&card.price, &card.was) {
                    (Some(price), Some(was)) => parts.push(format!("Was {was}, now reduced to {price}")),
                    (Some(price), None) => parts.push(price.clone()),
                    _ => {}
                }
            }
        }
    }
    parts.join(" ")
}

/// A larger image: book covers take a `fife` size, other Google images an `=s` size.
fn thumb(icon: &str) -> String {
    if icon.ends_with("?fife") { format!("{icon}=w512-h512") } else { format!("{icon}=s1024") }
}

/// The first `chars` characters of `text`, with `…` when it was longer.
fn cut(text: &str, chars: usize) -> String {
    text.char_indices().nth(chars).map_or_else(|| text.to_owned(), |(end, _)| format!("{}…", &text[..end]))
}

fn result_id(kind: Kind, index: usize, id: &str) -> String {
    let mut out = format!("{} {index} {id}", kind.prefix());
    let mut end = out.len().min(MAX_ID);
    while !out.is_char_boundary(end) {
        end -= 1;
    }
    out.truncate(end);
    out
}
