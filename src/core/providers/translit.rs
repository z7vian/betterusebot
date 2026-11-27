//! English to Malayalam, Hindi and Tamil transliteration through the Varnam public API.

use serde::Deserialize;

use super::{Ctx, Failure, Request, Response, Site, Step, encode};
use crate::core::answer::{Answer, Article, Content, Post, escape};

const HOST: &str = "https://api.varnamproject.com/tl";
const MAX_QUERY_CHARS: usize = 64;
const KEEP_SECS: u32 = 6 * 3600;

pub static MALAYALAM: Translit = Translit { lang: "ml" };
pub static HINDI: Translit = Translit { lang: "hi" };
pub static TAMIL: Translit = Translit { lang: "ta" };

pub struct Translit {
    lang: &'static str,
}

#[derive(Deserialize)]
struct Reply {
    success: bool,
    #[serde(default)]
    result: Vec<String>,
}

impl Site for Translit {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let query: String = ctx.query.chars().take(MAX_QUERY_CHARS).collect();
        let request = Request::get(format!("{HOST}/{}/{}", self.lang, encode(&query)))
            .header("Accept", "application/json")
            .keep(KEEP_SECS);
        Step::Next { request, carry: query }
    }

    fn step(&self, _ctx: &Ctx<'_>, carry: &str, response: &Response) -> Step {
        match response.status {
            200 => {}
            429 => return Step::Fail(Failure::RateLimited),
            401 | 403 => return Step::Fail(Failure::Blocked),
            _ => return Step::Fail(Failure::Changed),
        }
        match parse(&response.body) {
            Some(words) => Step::Done(answer(carry, &words)),
            None => Step::Fail(Failure::Changed),
        }
    }
}

/// The candidates of a Varnam reply, without repeats, in the server's order.
pub fn parse(body: &[u8]) -> Option<Vec<String>> {
    let reply: Reply = serde_json::from_slice(body).ok()?;
    if !reply.success {
        return None;
    }
    let mut words: Vec<String> = Vec::with_capacity(reply.result.len());
    for word in reply.result {
        if !word.is_empty() && !words.contains(&word) {
            words.push(word);
        }
    }
    Some(words)
}

fn answer(query: &str, words: &[String]) -> Answer {
    let results = words
        .iter()
        .take(super::MAX_RESULTS)
        .enumerate()
        .map(|(i, word)| {
            Article::new(format!("{i} 0"), word.clone(), Content::Text(Post::new(format!("<b>{}</b>", escape(word)))))
        })
        .collect();
    let button = format!("'{query}': {} transliterations for '{query}'", words.len());
    Answer { results, button: Some(button), next_offset: None }
}
