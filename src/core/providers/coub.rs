//! Coub (category 11): coubs, and the songs and artists of the coubs a search finds. The site has no song or artist
//! search, so Tracks and Artists list the music of the coubs that match the text.

use std::fmt::Write as _;

use serde::Deserialize;

use super::{Ctx, Failure, MAX_RESULTS, Request, Response, Site, Step, encode};
use crate::core::answer::{Answer, Article, Content, Post, Preview, escape};

const VIDEOS_PER_PAGE: u32 = 10;
const MUSIC_PER_PAGE: u32 = 25;
/// Telegram limits a result id to 64 bytes.
const ID_LIMIT: usize = 64;
const QUERY_SHOWN: usize = 24;

/// coub v2 (11, 1) and coub (11, 32): the same search; only the id prefix differs.
pub struct Videos {
    flag: char,
}

/// The songs used by the coubs that match.
pub struct Tracks;

/// The artists of the songs used by the coubs that match.
pub struct Artists;

pub static V2: Videos = Videos { flag: '1' };
pub static TRACKS: Tracks = Tracks;
pub static ARTISTS: Artists = Artists;
pub static COUB: Videos = Videos { flag: '0' };

#[derive(Deserialize)]
struct Search {
    #[serde(default)]
    total_pages: u32,
    coubs: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    id: u64,
    title: Option<String>,
    not_safe_for_work: Option<bool>,
    age_restricted: Option<bool>,
    file_versions: Option<FileVersions>,
    image_versions: Option<ImageVersions>,
    music: Option<Music>,
}

#[derive(Deserialize)]
struct FileVersions {
    share: Option<Share>,
}

#[derive(Deserialize)]
struct Share {
    default: Option<String>,
}

#[derive(Deserialize)]
struct ImageVersions {
    template: Option<String>,
}

#[derive(Deserialize)]
struct Music {
    id: Option<String>,
    title: Option<String>,
    artist_title: Option<String>,
    artist_id: Option<String>,
}

impl Item {
    /// Coubs marked for adults do not go to a public chat.
    fn restricted(&self) -> bool {
        self.not_safe_for_work == Some(true) || self.age_restricted == Some(true)
    }

    fn mp4(&self) -> Option<&str> {
        self.file_versions.as_ref()?.share.as_ref()?.default.as_deref().filter(|url| !url.is_empty())
    }

    fn thumb(&self) -> Option<&str> {
        self.image_versions.as_ref()?.template.as_deref().filter(|url| !url.is_empty())
    }

    fn title(&self) -> &str {
        self.title.as_deref().unwrap_or_default()
    }
}

impl Music {
    fn song_id(&self) -> Option<&str> {
        non_empty(self.id.as_deref())
    }

    fn song_title(&self) -> &str {
        non_empty(self.title.as_deref()).or_else(|| self.song_id()).unwrap_or_default()
    }

    fn artist_name(&self) -> &str {
        non_empty(self.artist_title.as_deref()).or_else(|| self.artist_id()).unwrap_or_default()
    }

    fn artist_id(&self) -> Option<&str> {
        non_empty(self.artist_id.as_deref())
    }
}

fn non_empty(text: Option<&str>) -> Option<&str> {
    text.filter(|t| !t.trim().is_empty())
}

fn search_request(ctx: &Ctx<'_>, per_page: u32) -> Request {
    let page = page(ctx);
    let url = format!("https://coub.com/api/v2/search/coubs?q={}&per_page={per_page}&page={page}", encode(ctx.query));
    Request::get(url).header("Accept", "application/json")
}

/// The page to ask for: the previous answer's `next_offset`, or the first.
fn page(ctx: &Ctx<'_>) -> u32 {
    ctx.offset.parse().ok().filter(|page| *page >= 1).unwrap_or(1)
}

fn parse(response: &Response) -> Result<Search, Failure> {
    match response.status {
        200..=299 => {}
        429 => return Err(Failure::RateLimited),
        401 | 403 => return Err(Failure::Blocked),
        500..=599 => return Err(Failure::Network),
        _ => return Err(Failure::Changed),
    }
    serde_json::from_slice(&response.body).map_err(|_| Failure::Changed)
}

fn shown(query: &str) -> String {
    let mut chars = query.chars();
    let head: String = chars.by_ref().take(QUERY_SHOWN).collect();
    if chars.next().is_some() { format!("{}…", head.trim_end()) } else { head }
}

fn finish(ctx: &Ctx<'_>, total_pages: u32, results: Vec<Article>) -> Step {
    let button = if results.is_empty() {
        format!("No results for '{}'", shown(ctx.query))
    } else {
        format!("Displaying {} results for '{}'", results.len(), shown(ctx.query))
    };
    let page = page(ctx);
    let next_offset = (page < total_pages).then(|| (page + 1).to_string());
    Step::Done(Answer { results, button: Some(button), next_offset })
}

/// `coub <kind> <page> <index> <name>`; the name is left out when it would not fit.
fn result_id(kind: &str, page: u32, index: usize, name: &str) -> String {
    let id = format!("coub {kind} {page} {index} {name}");
    if id.len() <= ID_LIMIT { id } else { format!("coub {kind} {page} {index}") }
}

fn music_url(path: &str) -> String {
    let path: Vec<String> = path.split('/').map(encode).collect();
    format!("https://coub.com/music/{}", path.join("/"))
}

/// A message with a bold link and, when there is one, a quoted note.
fn card(url: &str, title: &str, note: Option<&str>) -> Content {
    let mut html = format!("<b><a href=\"{}\">{}</a></b>", escape(url), escape(title));
    if let Some(note) = note {
        let _ = write!(html, " \n<blockquote expandable>{}</blockquote>", escape(note));
    }
    Content::Text(Post::new(html).preview(Preview::Auto))
}

impl Site for Videos {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        Step::Next { request: search_request(ctx, VIDEOS_PER_PAGE), carry: String::new() }
    }

    fn step(&self, ctx: &Ctx<'_>, _carry: &str, response: &Response) -> Step {
        let search = match parse(response) {
            Ok(search) => search,
            Err(failure) => return Step::Fail(failure),
        };
        let page = page(ctx);
        let mut results = Vec::new();
        for coub in &search.coubs {
            if coub.restricted() || results.len() == MAX_RESULTS {
                continue;
            }
            let (Some(mp4), Some(thumb)) = (coub.mp4(), coub.thumb()) else { continue };
            let id = format!("coub {} {page} {} {}", self.flag, results.len(), coub.id);
            let title = if coub.title().is_empty() { "Coub" } else { coub.title() };
            let content = Content::Video { url: mp4.to_owned(), caption: None };
            results.push(Article::new(id, title, content).thumb(thumb));
        }
        finish(ctx, search.total_pages, results)
    }
}

impl Site for Tracks {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        Step::Next { request: search_request(ctx, MUSIC_PER_PAGE), carry: String::new() }
    }

    fn step(&self, ctx: &Ctx<'_>, _carry: &str, response: &Response) -> Step {
        let search = match parse(response) {
            Ok(search) => search,
            Err(failure) => return Step::Fail(failure),
        };
        let page = page(ctx);
        let mut seen: Vec<&str> = Vec::new();
        let mut results = Vec::new();
        for coub in &search.coubs {
            let Some(music) = coub.music.as_ref() else { continue };
            let Some(song) = music.song_id() else { continue };
            if seen.contains(&song) || results.len() == MAX_RESULTS {
                continue;
            }
            seen.push(song);
            let title = [music.song_title(), music.artist_name()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let url = music_url(song);
            let note = non_empty(Some(coub.title()));
            let mut article =
                Article::new(result_id("tracks", page, results.len(), song), &title, card(&url, &title, note))
                    .url(&url);
            if let Some(note) = note {
                article = article.description(note);
            }
            results.push(article);
        }
        finish(ctx, search.total_pages, results)
    }
}

impl Site for Artists {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        Step::Next { request: search_request(ctx, MUSIC_PER_PAGE), carry: String::new() }
    }

    fn step(&self, ctx: &Ctx<'_>, _carry: &str, response: &Response) -> Step {
        let search = match parse(response) {
            Ok(search) => search,
            Err(failure) => return Step::Fail(failure),
        };
        let page = page(ctx);
        let mut seen: Vec<&str> = Vec::new();
        let mut results = Vec::new();
        for coub in &search.coubs {
            let Some(music) = coub.music.as_ref() else { continue };
            let Some(artist) = music.artist_id() else { continue };
            if seen.contains(&artist) || results.len() == MAX_RESULTS {
                continue;
            }
            seen.push(artist);
            let name = music.artist_name();
            let url = music_url(artist);
            let mut article =
                Article::new(result_id("artists", page, results.len(), artist), name, card(&url, name, None)).url(&url);
            if let Some(song) = non_empty(Some(music.song_title())) {
                article = article.description(song);
            }
            results.push(article);
        }
        finish(ctx, search.total_pages, results)
    }
}
