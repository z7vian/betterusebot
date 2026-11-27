//! Telegram Formatting (category 9): the query sent as `MarkdownV2`, HTML, legacy Markdown or a rich message, read
//! the way the Bot API reads them.

use super::answer::{Answer, Article, Content, Post, Preview, escape};
use super::catalog::ProviderId;
use super::icons;

pub const BUTTON: &str = "Send this message to the required chat";

/// Errors longer than this are cut to fit the button above the results.
const ERROR_CHARS: usize = 64;
const EMPTY: &str = "Message text is empty";

pub fn answer(provider: ProviderId, query: &str) -> Answer {
    match provider {
        1 => rendered(
            "fmt_MDv2_render",
            "Render as MarkdownV2",
            " ✨ Tap here to send this message (as MarkdownV2) to the required chat ",
            Some(icons::MARKDOWN),
            markdown_v2(query),
        ),
        2 => rendered(
            "fmt_HTML_render",
            "Render as HTML",
            " ✨ Tap here to send this message (as HTML) to the required chat ",
            Some(icons::HTML),
            check_html(query).map(|()| query.to_owned()),
        ),
        3 => rendered(
            "fmt_MD_render",
            "Render as Markdown (This is a legacy mode, retained…",
            " ✨ Tap here to send this message (as Markdown legacy mode) to the required chat ",
            None,
            markdown(query),
        ),
        4 => rich(
            "fmt_rt_HTML_render",
            "Render as RichText HTML",
            "✨ Tap here to send this rich message (as HTML) to the required chat",
            icons::HTML,
            query,
            false,
        ),
        5 => rich(
            "fmt_rt_markdown_render",
            "Render as RichText Markdown",
            "✨ Tap here to send this rich message (as Markdown) to the required chat",
            icons::MARKDOWN,
            query,
            true,
        ),
        _ => Answer::default(),
    }
}

fn rendered(id: &str, title: &str, description: &str, icon: Option<&str>, html: Result<String, String>) -> Answer {
    match html {
        Ok(html) => {
            let post = Post::new(html).preview(Preview::Auto);
            let article = Article::new(id, title, Content::Text(post)).description(description);
            one(match icon {
                Some(icon) => article.thumb(icon),
                None => article,
            })
        }
        Err(error) => {
            Answer { results: Vec::new(), button: Some(error.chars().take(ERROR_CHARS).collect()), next_offset: None }
        }
    }
}

fn rich(id: &str, title: &str, description: &str, icon: &str, query: &str, markdown: bool) -> Answer {
    if query.is_empty() {
        return Answer { button: Some(BUTTON.to_owned()), ..Answer::default() };
    }
    let content = Content::Rich { source: query.to_owned(), markdown };
    one(Article::new(id, title, content).description(description).thumb(icon))
}

fn one(article: Article) -> Answer {
    Answer { results: vec![article], button: Some(BUTTON.to_owned()), next_offset: None }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Kind {
    Bold,
    Italic,
    Underline,
    Strike,
    Spoiler,
    Code,
    /// Code block with its language, empty if none.
    Pre(String),
    Link(String),
    /// Custom emoji by its id.
    Emoji(String),
    /// Block quote, expandable when true.
    Quote(bool),
}

impl Kind {
    /// The name the Bot API uses for this entity in its errors.
    fn name(&self) -> &'static str {
        match self {
            Kind::Bold => "Bold",
            Kind::Italic => "Italic",
            Kind::Underline => "Underline",
            Kind::Strike => "Strikethrough",
            Kind::Spoiler => "Spoiler",
            Kind::Code => "Code",
            Kind::Pre(language) if language.is_empty() => "Pre",
            Kind::Pre(_) => "PreCode",
            Kind::Link(_) => "TextUrl",
            Kind::Emoji(_) => "CustomEmoji",
            Kind::Quote(_) => "Blockquote",
        }
    }
}

/// An entity over `text[start..end]`.
struct Span {
    kind: Kind,
    start: usize,
    end: usize,
}

/// Reads `MarkdownV2` into Telegram HTML, or returns the Bot API's error for it.
pub fn markdown_v2(src: &str) -> Result<String, String> {
    V2 { src, i: 0, text: String::with_capacity(src.len()), spans: Vec::new(), open: Vec::new(), quote: None }.run()
}

struct V2<'a> {
    src: &'a str,
    i: usize,
    text: String,
    spans: Vec<Span>,
    /// Entities begun and not ended: kind, byte offset of their markup in `src`, start in `text`.
    open: Vec<(Kind, usize, usize)>,
    /// The block quote being read: start in `text`, and whether it is expandable.
    quote: Option<(usize, bool)>,
}

impl V2<'_> {
    fn at(&self, i: usize) -> u8 {
        self.src.as_bytes().get(i).copied().unwrap_or(0)
    }

    fn run(mut self) -> Result<String, String> {
        while self.i < self.src.len() {
            self.step()?;
        }
        self.end_quote();
        if let Some((kind, byte, _)) = self.open.last() {
            return Err(format!("Can't find end of {} entity at byte offset {byte}", kind.name()));
        }
        finish(&self.text, self.spans)
    }

    fn step(&mut self) -> Result<(), String> {
        let c = self.at(self.i);
        let code = matches!(self.open.last(), Some((Kind::Code | Kind::Pre(_), ..)));
        let line_start = self.i == 0 || self.at(self.i - 1) == b'\n';
        if !code && line_start && c != b'>' {
            self.end_quote();
        }
        if c == b'\\' && (1..=126).contains(&self.at(self.i + 1)) {
            self.text.push(char::from(self.at(self.i + 1)));
            self.i += 2;
            return Ok(());
        }
        // An empty bold before `>` starts a new quote right after another: `**>`.
        if !code && c == b'>' && (self.text.is_empty() || self.text.ends_with('\n')) {
            if self.quote.is_none() {
                self.quote = Some((self.text.len(), false));
            }
            self.i += 1;
            return Ok(());
        }
        if !code
            && self.quote.is_some()
            && c == b'|'
            && self.at(self.i + 1) == b'|'
            && matches!(self.at(self.i + 2), b'\n' | 0)
            && !matches!(self.open.last(), Some((Kind::Spoiler, ..)))
        {
            self.quote = self.quote.map(|(start, _)| (start, true));
            self.i += 2;
            return Ok(());
        }
        let reserved: &[u8] = if code { b"`" } else { b"_*[]()~`>#+-=|{}.!" };
        if !reserved.contains(&c) {
            let ch = char_at(self.src, self.i);
            self.text.push(ch);
            self.i += ch.len_utf8();
            return Ok(());
        }
        let next = (self.at(self.i + 1), self.at(self.i + 2));
        let closes = self.open.last().is_some_and(|(kind, ..)| ends(kind, c, next));
        if closes { self.end_entity() } else { self.begin_entity(c) }
    }

    fn begin_entity(&mut self, c: u8) -> Result<(), String> {
        let byte = self.i;
        let second = self.at(self.i + 1);
        let (kind, len) = match c {
            b'_' if second == b'_' => (Kind::Underline, 2),
            b'_' => (Kind::Italic, 1),
            b'*' => (Kind::Bold, 1),
            b'~' => (Kind::Strike, 1),
            b'|' if second == b'|' => (Kind::Spoiler, 2),
            b'[' => (Kind::Link(String::new()), 1),
            b'!' if second == b'[' => (Kind::Emoji(String::new()), 2),
            b'`' if second == b'`' && self.at(self.i + 2) == b'`' => {
                let (language, code_start) = fence(self.src, self.i + 3);
                self.i = code_start;
                self.open.push((Kind::Pre(language), byte, self.text.len()));
                return Ok(());
            }
            b'`' => (Kind::Code, 1),
            _ => {
                return Err(format!(
                    "Character '{}' is reserved and must be escaped with the preceding '\\'",
                    char::from(c)
                ));
            }
        };
        self.i += len;
        self.open.push((kind, byte, self.text.len()));
        Ok(())
    }

    fn end_entity(&mut self) -> Result<(), String> {
        let Some((kind, _, start)) = self.open.pop() else { return Ok(()) };
        let empty = start == self.text.len();
        let kind = match kind {
            Kind::Underline | Kind::Spoiler => {
                self.i += 2;
                Some(kind)
            }
            Kind::Pre(_) => {
                self.i += 3;
                Some(kind)
            }
            Kind::Link(_) => {
                self.i += 1;
                let url = if self.at(self.i) == b'(' { self.read_url("a URL")? } else { self.text[start..].to_owned() };
                link(&url).map(Kind::Link)
            }
            Kind::Emoji(_) => {
                self.i += 1;
                if self.at(self.i) != b'(' {
                    return Err("Custom emoji entity must contain a tg://emoji URL".to_owned());
                }
                let url = self.read_url("a custom emoji URL")?;
                Some(Kind::Emoji(emoji_id(&url).ok_or("Invalid custom emoji identifier specified")?))
            }
            _ => {
                self.i += 1;
                Some(kind)
            }
        };
        if let (false, Some(kind)) = (empty, kind) {
            self.spans.push(Span { kind, start, end: self.text.len() });
        }
        Ok(())
    }

    /// Reads the `(...)` part at `self.i`, where `)` and `\` are escaped.
    fn read_url(&mut self, what: &str) -> Result<String, String> {
        let src = self.src;
        let bytes = src.as_bytes();
        let begin = self.i + 1;
        let mut i = begin;
        let mut url = String::new();
        while i < bytes.len() && bytes[i] != b')' {
            if bytes[i] == b'\\' && (1..=126).contains(&self.at(i + 1)) {
                url.push(char::from(bytes[i + 1]));
                i += 2;
            } else {
                let ch = char_at(src, i);
                url.push(ch);
                i += ch.len_utf8();
            }
        }
        if i >= bytes.len() {
            return Err(format!("Can't find end of {what} at byte offset {begin}"));
        }
        self.i = i + 1;
        Ok(url)
    }

    fn end_quote(&mut self) {
        if let Some((start, expandable)) = self.quote.take() {
            // The line break after the last quoted line is outside the quote.
            let end = self.text.strip_suffix('\n').map_or(self.text.len(), str::len);
            self.spans.push(Span { kind: Kind::Quote(expandable), start, end });
        }
    }
}

/// Whether `c`, followed by `next`, ends the innermost open entity `kind`.
fn ends(kind: &Kind, c: u8, next: (u8, u8)) -> bool {
    match kind {
        Kind::Bold => c == b'*',
        Kind::Italic => c == b'_' && next.0 != b'_',
        Kind::Underline => c == b'_' && next.0 == b'_',
        Kind::Strike => c == b'~',
        Kind::Spoiler => c == b'|' && next.0 == b'|',
        Kind::Code => c == b'`',
        Kind::Pre(_) => c == b'`' && next == (b'`', b'`'),
        Kind::Link(_) | Kind::Emoji(_) => c == b']',
        Kind::Quote(_) => false,
    }
}

/// Reads legacy Markdown (`*bold*`, `_italic_`, `` `code` ``, ```` ```pre``` ````, `[text](url)`) into Telegram
/// HTML, or returns the Bot API's error for it.
pub fn markdown(src: &str) -> Result<String, String> {
    let bytes = src.as_bytes();
    let at = |n: usize| bytes.get(n).copied().unwrap_or(0);
    let mut text = String::with_capacity(src.len());
    let mut spans = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'\\' && matches!(at(i + 1), b'_' | b'*' | b'`' | b'[') {
            text.push(char::from(bytes[i + 1]));
            i += 2;
            continue;
        }
        if !matches!(c, b'_' | b'*' | b'`' | b'[') {
            let ch = char_at(src, i);
            text.push(ch);
            i += ch.len_utf8();
            continue;
        }
        let begin = i;
        let end_char = if c == b'[' { b']' } else { c };
        i += 1;
        let mut pre = None;
        if c == b'`' && at(i) == b'`' && at(i + 1) == b'`' {
            let (language, code_start) = fence(src, i + 2);
            pre = Some(language);
            i = code_start;
        }
        let start = text.len();
        while i < bytes.len() && (bytes[i] != end_char || (pre.is_some() && (at(i + 1), at(i + 2)) != (b'`', b'`'))) {
            let ch = char_at(src, i);
            text.push(ch);
            i += ch.len_utf8();
        }
        if i >= bytes.len() {
            return Err(format!("Can't find end of the entity starting at byte offset {begin}"));
        }
        let is_pre = pre.is_some();
        let kind = match c {
            b'_' => Some(Kind::Italic),
            b'*' => Some(Kind::Bold),
            b'[' => {
                let url = if at(i + 1) == b'(' {
                    let from = i + 2;
                    i = from + bytes[from..].iter().position(|&b| b == b')').unwrap_or(bytes.len() - from);
                    src[from..i].to_owned()
                } else {
                    text[start..].to_owned()
                };
                link(&url).map(Kind::Link)
            }
            _ => Some(pre.map_or(Kind::Code, Kind::Pre)),
        };
        if let (true, Some(kind)) = (start < text.len(), kind) {
            spans.push(Span { kind, start, end: text.len() });
        }
        i += if is_pre { 3 } else { 1 };
    }
    finish(&text, spans)
}

/// Reads the language after an opening code fence that ends at `i`, then skips one line break; returns the
/// language (empty if none) and where the code starts.
fn fence(src: &str, mut i: usize) -> (String, usize) {
    let bytes = src.as_bytes();
    let at = |n: usize| bytes.get(n).copied().unwrap_or(0);
    let mut end = i;
    while end < bytes.len() && !bytes[end].is_ascii_whitespace() && bytes[end] != b'`' {
        end += 1;
    }
    let mut language = String::new();
    if end != i && end < bytes.len() && bytes[end] != b'`' {
        src[i..end].clone_into(&mut language);
        i = end;
    }
    match (at(i), at(i + 1)) {
        (b'\n', b'\r') | (b'\r', b'\n') => i += 2,
        (b'\n' | b'\r', _) => i += 1,
        _ => {}
    }
    (language, i)
}

/// The tags Telegram's HTML accepts.
const TAGS: &[&str] = &[
    "a",
    "b",
    "strong",
    "i",
    "em",
    "u",
    "ins",
    "s",
    "strike",
    "del",
    "tg-spoiler",
    "span",
    "code",
    "pre",
    "blockquote",
    "tg-emoji",
    "tg-time",
];

/// Checks Telegram HTML the way the Bot API does: known tags only, each closed in order.
pub fn check_html(src: &str) -> Result<(), String> {
    let bytes = src.as_bytes();
    let at = |n: usize| bytes.get(n).copied().unwrap_or(0);
    let mut open: Vec<String> = Vec::new();
    let mut visible = false;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            visible |= !bytes[i].is_ascii_whitespace();
            i += 1;
            continue;
        }
        let begin = i;
        i += 1;
        let closing = at(i) == b'/';
        if closing {
            i += 1;
        }
        let name_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
            i += 1;
        }
        let name = src[name_start..i].to_ascii_lowercase();
        if closing {
            let Some(expected) = open.pop() else {
                return Err(format!("Unexpected end tag at byte offset {begin}"));
            };
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if at(i) != b'>' {
                return Err(format!("Unclosed end tag at byte offset {begin}"));
            }
            if name != expected {
                return Err(format!(
                    "Unmatched end tag at byte offset {begin}, expected \"</{expected}>\", found \"</{name}>\""
                ));
            }
            i += 1;
            continue;
        }
        if i >= bytes.len() {
            return Err(format!("Unclosed start tag at byte offset {begin}"));
        }
        if !TAGS.contains(&name.as_str()) {
            return Err(format!("Unsupported start tag \"{name}\" at byte offset {begin}"));
        }
        let (class, end) =
            read_attributes(src, i).ok_or_else(|| format!("Unclosed start tag at byte offset {begin}"))?;
        if name == "span" && class.as_deref() != Some("tg-spoiler") {
            return Err(format!("Tag \"span\" must have class \"tg-spoiler\" at byte offset {begin}"));
        }
        open.push(name);
        i = end;
    }
    if let Some(name) = open.last() {
        return Err(format!("Can't find end tag corresponding to start tag \"{name}\""));
    }
    if visible { Ok(()) } else { Err(EMPTY.to_owned()) }
}

/// Reads a start tag's attributes from `i` to its `>`; returns its `class` and the offset after the `>`, or `None`
/// if the tag never ends.
fn read_attributes(src: &str, mut i: usize) -> Option<(Option<String>, usize)> {
    let bytes = src.as_bytes();
    let mut class = None;
    loop {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        match *bytes.get(i)? {
            b'>' => return Some((class, i + 1)),
            b'=' => i += 1,
            _ => {}
        }
        let key_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' && bytes[i] != b'>' {
            i += 1;
        }
        let key = src[key_start..i].to_ascii_lowercase();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if *bytes.get(i)? != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let value = if let quote @ (b'"' | b'\'') = *bytes.get(i)? {
            let from = i + 1;
            i = from + bytes[from..].iter().position(|&b| b == quote)?;
            let value = &src[from..i];
            i += 1;
            value
        } else {
            let from = i;
            while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                i += 1;
            }
            &src[from..i]
        };
        if key == "class" {
            class = Some(value.to_owned());
        }
    }
}

/// The char at byte offset `i`, which is on a char boundary.
fn char_at(src: &str, i: usize) -> char {
    src[i..].chars().next().unwrap_or_default()
}

/// The link Telegram makes of a `[text](url)` target, or `None` when it makes none.
fn link(url: &str) -> Option<String> {
    let url = url.trim();
    if url.is_empty() || url.contains(char::is_whitespace) {
        return None;
    }
    let lower = url.to_ascii_lowercase();
    if ["http://", "https://", "tg:", "ton:"].iter().any(|scheme| lower.starts_with(scheme)) {
        return Some(url.to_owned());
    }
    if lower.contains("://") {
        return None;
    }
    let host = url.find(['/', '?', '#']).map_or(url, |end| &url[..end]);
    let domain = host.contains('.') && !host.starts_with('.') && !host.ends_with('.');
    domain.then(|| format!("http://{url}"))
}

/// The id in a `tg://emoji?id=<id>` link.
fn emoji_id(url: &str) -> Option<String> {
    let id: i64 = url.strip_prefix("tg://emoji?id=")?.parse().ok()?;
    (id > 0).then(|| id.to_string())
}

fn finish(text: &str, spans: Vec<Span>) -> Result<String, String> {
    if text.trim().is_empty() { Err(EMPTY.to_owned()) } else { Ok(to_html(text, spans)) }
}

/// Writes text with its entities as Telegram HTML. Entities that cross are split so the tags nest.
fn to_html(text: &str, mut spans: Vec<Span>) -> String {
    spans.retain(|s| s.start < s.end);
    spans.sort_by(|a, b| a.start.cmp(&b.start).then(b.end.cmp(&a.end)));
    let mut cuts: Vec<usize> = spans.iter().flat_map(|s| [s.start, s.end]).collect();
    cuts.push(text.len());
    cuts.sort_unstable();
    cuts.dedup();
    let mut out = String::with_capacity(text.len() * 2);
    let mut open: Vec<&Span> = Vec::new();
    let mut next = 0;
    let mut pos = 0;
    for cut in cuts {
        out.push_str(&escape(&text[pos..cut]));
        pos = cut;
        if let Some(depth) = open.iter().position(|s| s.end == cut) {
            for span in open[depth..].iter().rev() {
                close_tag(&mut out, &span.kind);
            }
            let kept: Vec<&Span> = open.split_off(depth).into_iter().filter(|s| s.end != cut).collect();
            for span in &kept {
                open_tag(&mut out, &span.kind);
            }
            open.extend(kept);
        }
        while let Some(span) = spans.get(next).filter(|s| s.start == cut) {
            open_tag(&mut out, &span.kind);
            open.push(span);
            next += 1;
        }
    }
    out
}

fn open_tag(out: &mut String, kind: &Kind) {
    match kind {
        Kind::Bold => out.push_str("<b>"),
        Kind::Italic => out.push_str("<i>"),
        Kind::Underline => out.push_str("<u>"),
        Kind::Strike => out.push_str("<s>"),
        Kind::Spoiler => out.push_str("<tg-spoiler>"),
        Kind::Code => out.push_str("<code>"),
        Kind::Pre(language) if language.is_empty() => out.push_str("<pre>"),
        Kind::Pre(language) => {
            out.push_str("<pre><code class=\"language-");
            out.push_str(&escape(language));
            out.push_str("\">");
        }
        Kind::Link(url) => {
            out.push_str("<a href=\"");
            out.push_str(&escape(url));
            out.push_str("\">");
        }
        Kind::Emoji(id) => {
            out.push_str("<tg-emoji emoji-id=\"");
            out.push_str(id);
            out.push_str("\">");
        }
        Kind::Quote(false) => out.push_str("<blockquote>"),
        Kind::Quote(true) => out.push_str("<blockquote expandable>"),
    }
}

fn close_tag(out: &mut String, kind: &Kind) {
    out.push_str(match kind {
        Kind::Bold => "</b>",
        Kind::Italic => "</i>",
        Kind::Underline => "</u>",
        Kind::Strike => "</s>",
        Kind::Spoiler => "</tg-spoiler>",
        Kind::Code => "</code>",
        Kind::Pre(language) if language.is_empty() => "</pre>",
        Kind::Pre(_) => "</code></pre>",
        Kind::Link(_) => "</a>",
        Kind::Emoji(_) => "</tg-emoji>",
        Kind::Quote(_) => "</blockquote>",
    });
}
