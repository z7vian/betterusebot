//! tg `MtProto` API (category 4, provider 17): the constructors and methods of the TL schema Telegram Desktop ships,
//! searched by name.

use super::botapi::{bad_status, rank, shorten};
use super::{Ctx, Failure, MAX_RESULTS, Request, Response, Site, Step};
use crate::core::answer::{Answer, Article, Content, Post, Preview, escape};

const SCHEMA_URL: &str =
    "https://raw.githubusercontent.com/telegramdesktop/tdesktop/dev/Telegram/SourceFiles/mtproto/scheme/api.tl";
const SCHEMA_KEEP_SECS: u32 = 21_600;
const DOCS_URL: &str = "https://core.telegram.org";
const POST_CHARS: usize = 3000;

pub struct MtProto;

pub static MTPROTO: MtProto = MtProto;

impl Site for MtProto {
    fn start(&self, _ctx: &Ctx<'_>) -> Step {
        Step::Next { request: Request::get(SCHEMA_URL).keep(SCHEMA_KEEP_SECS), carry: String::new() }
    }

    fn step(&self, ctx: &Ctx<'_>, _carry: &str, response: &Response) -> Step {
        if let Some(failure) = bad_status(response.status) {
            return Step::Fail(failure);
        }
        match Schema::parse(&response.text()) {
            Some(schema) => Step::Done(schema.answer(ctx.query, ctx.offset)),
            None => Step::Fail(Failure::Changed),
        }
    }
}

/// One constructor or method: the schema line `name#id params = Result;`.
struct Entry<'a> {
    name: &'a str,
    id: &'a str,
    result: &'a str,
    /// The line without its closing `;`.
    line: &'a str,
    method: bool,
}

impl Entry<'_> {
    /// The name without its namespace: `sendMessage` for `messages.sendMessage`.
    fn short_name(&self) -> &str {
        self.name.rsplit_once('.').map_or(self.name, |(_, short)| short)
    }

    fn url(&self) -> String {
        let kind = if self.method { "method" } else { "constructor" };
        format!("{DOCS_URL}/{kind}/{}", self.name)
    }

    fn article(&self, position: usize) -> Article {
        let url = self.url();
        let kind = if self.method { "method" } else { "constructor" };
        let html = format!(
            "<b><a href=\"{}\">{}</a></b>\n<blockquote expandable>{}</blockquote>",
            escape(&url),
            escape(self.name),
            escape(&shorten(self.line, POST_CHARS)),
        );
        let post = Post::new(html).preview(Preview::Url(url.clone()));
        let description = format!("{}#{} = {}", self.name, self.id, self.result);
        Article::new(format!("tl tdesktop {kind} {position}"), self.name, Content::Text(post))
            .description(description)
            .url(url)
    }
}

/// The schema, indexed.
struct Schema<'a> {
    layer: Option<&'a str>,
    entries: Vec<Entry<'a>>,
}

impl<'a> Schema<'a> {
    fn parse(text: &'a str) -> Option<Schema<'a>> {
        let mut layer = None;
        let mut method = false;
        let mut entries = Vec::new();
        for line in text.lines().map(str::trim) {
            if let Some(comment) = line.strip_prefix("//") {
                if let Some(number) = comment.trim().strip_prefix("LAYER") {
                    layer = Some(number.trim()).filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
                }
            } else if line == "---functions---" {
                method = true;
            } else if line == "---types---" {
                method = false;
            } else if let Some(entry) = entry(line, method) {
                entries.push(entry);
            }
        }
        if entries.is_empty() {
            return None;
        }
        Some(Schema { layer, entries })
    }

    fn answer(&self, query: &str, offset: &str) -> Answer {
        let mut found: Vec<(u8, bool, usize)> = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(at, entry)| {
                let tier = rank(entry.name, query)?.min(rank(entry.short_name(), query).unwrap_or(u8::MAX));
                Some((tier, !entry.method, at))
            })
            .collect();
        found.sort_unstable();
        let from = offset.parse::<usize>().unwrap_or(0);
        let results = found
            .iter()
            .enumerate()
            .skip(from)
            .take(MAX_RESULTS)
            .map(|(position, &(_, _, at))| self.entries[at].article(position))
            .collect();
        let next = from.saturating_add(MAX_RESULTS);
        let count = found.len();
        let button = match self.layer {
            Some(layer) => format!("Layer {layer}: Found {count} results for '{query}'"),
            None => format!("Found {count} results for '{query}'"),
        };
        Answer { results, button: Some(button), next_offset: (next < count).then(|| next.to_string()) }
    }
}

/// The entry a schema line declares; None for anything that is not `name#hex params = Result;`.
fn entry(line: &str, method: bool) -> Option<Entry<'_>> {
    let line = line.strip_suffix(';')?;
    let (head, result) = line.rsplit_once('=')?;
    let (name, id) = head.split_whitespace().next()?.split_once('#')?;
    if name.is_empty() || id.is_empty() || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(Entry { name, id, result: result.trim(), line, method })
}
