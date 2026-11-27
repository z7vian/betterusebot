//! Urban Dictionary (category 5, provider 39): terms that start like the query, each with a short preview of its
//! first definition.

use serde::Deserialize;

use super::{Ctx, Failure, MAX_RESULTS, Request, Response, Site, Step, encode};
use crate::core::answer::{Answer, Article, Content, Post, escape};

const ENDPOINT: &str = "https://api.urbandictionary.com/v0/autocomplete-extra?term=";
const PAGE: &str = "https://www.urbandictionary.com/define.php?term=";
const KEEP_SECS: u32 = 3 * 3600;
const BUTTON_QUERY_CHARS: usize = 30;

pub static URBAN: Urban = Urban;

pub struct Urban;

#[derive(Deserialize)]
struct Reply {
    results: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    term: String,
    #[serde(default)]
    preview: String,
}

impl Site for Urban {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let request = Request::get(format!("{ENDPOINT}{}", encode(ctx.query)))
            .header("Accept", "application/json")
            .keep(KEEP_SECS);
        Step::Next { request, carry: String::new() }
    }

    fn step(&self, ctx: &Ctx<'_>, _carry: &str, response: &Response) -> Step {
        match response.status {
            200 => {}
            429 => return Step::Fail(Failure::RateLimited),
            401 | 403 => return Step::Fail(Failure::Blocked),
            _ => return Step::Fail(Failure::Changed),
        }
        match parse(&response.body) {
            Some(entries) => Step::Done(answer(ctx.query, &entries)),
            None => Step::Fail(Failure::Changed),
        }
    }
}

/// The `(term, preview)` pairs of an `autocomplete-extra` reply, in the server's order.
pub fn parse(body: &[u8]) -> Option<Vec<(String, String)>> {
    let reply: Reply = serde_json::from_slice(body).ok()?;
    Some(
        reply
            .results
            .into_iter()
            .filter(|entry| !entry.term.trim().is_empty())
            .map(|entry| (entry.term, entry.preview))
            .collect(),
    )
}

fn answer(query: &str, entries: &[(String, String)]) -> Answer {
    let results: Vec<Article> = entries
        .iter()
        .take(MAX_RESULTS)
        .enumerate()
        .map(|(i, (term, preview))| {
            let link = format!("{PAGE}{}", encode(term));
            let mut html = format!("<b><a href=\"{}\">{}</a></b>", escape(&link), escape(term));
            let preview = preview.trim();
            if !preview.is_empty() {
                html.push_str("\n<blockquote expandable>");
                html.push_str(&escape(preview));
                html.push_str("</blockquote>");
            }
            let article = Article::new(format!("{i} 0"), term.clone(), Content::Text(Post::new(html)));
            if preview.is_empty() { article } else { article.description(preview) }
        })
        .collect();
    let shown: String = query.chars().take(BUTTON_QUERY_CHARS).collect();
    let button = format!("Found {} results for '{shown}'", results.len());
    Answer { results, button: Some(button), next_offset: None }
}
