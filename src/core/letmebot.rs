//! Let Me Bot (category 6, provider 81): links that search the query on 14 sites.

use super::answer::{Answer, Article, Content, Post, Preview, escape};

pub const BUTTON: &str = "Enter a Search Term and Select your requrired Search Provider";

struct Engine {
    id: &'static str,
    label: &'static str,
    /// The URL up to the query.
    head: &'static str,
    /// The URL after the query.
    tail: &'static str,
    /// Spaces stay `%20` instead of becoming `+`: the query is a path segment there.
    in_path: bool,
    thumb: Option<&'static str>,
}

const fn engine(id: &'static str, label: &'static str, head: &'static str, thumb: Option<&'static str>) -> Engine {
    Engine { id, label, head, tail: "", in_path: false, thumb }
}

const ENGINES: &[Engine] = &[
    engine("letme_google", "🔎 Google", "http://google.com/search?q=", None),
    engine("letme_ddg", "🦆 DuckDuckGo", "https://duckduckgo.com/?q=", None),
    engine("letme_bing", "📰 Bing", "https://bing.com/search?q=", None),
    engine("letme_bing-images", "🖼\u{fe0f} Bing Images", "https://www.bing.com/images/search?q=", None),
    engine("letme_startpage", "🔎 Startpage", "https://www.startpage.com/do/dsearch?query=", None),
    engine(
        "letme_youtube",
        "📺 YouTube",
        "https://www.youtube.com/results?search_query=",
        Some("https://upload.wikimedia.org/wikipedia/commons/e/ef/Youtube_logo.png"),
    ),
    engine("letme_ecosia", "🌳 Ecosia", "https://ecosia.org/search?q=", None),
    Engine {
        id: "letme_wiki",
        label: "📚 Wikipedia",
        head: "https://en.wikipedia.org/wiki/Special:Search/",
        tail: "",
        in_path: true,
        thumb: None,
    },
    engine("letme_Wikihow", "📖 Wikihow", "https://en.wikihow.com/wikiHowTo?search=", None),
    engine("letme_urbandictionary", "📖 Urban Dictionary", "https://www.urbandictionary.com/define.php?term=", None),
    engine("letme_lmgtfy", "🔎  Let Me Google That For You", "https://lmgtfy.com/?q=", None),
    engine(
        "letme_amazon",
        "🛒 Amazon",
        "https://www.amazon.in/s?field-keywords=",
        Some("https://upload.wikimedia.org/wikipedia/commons/d/de/Amazon_icon.png"),
    ),
    engine(
        "letme_telethondocs",
        "📖 Telethon Docs",
        "https://lonamiwebs.github.io/Telethon/?q=",
        Some("https://github.com/LonamiWebs/Telethon/raw/6ab8571/logo.svg"),
    ),
    Engine {
        id: "letme_pyrogramsdocs",
        label: "📖 PyroTGFork Docs",
        head: "https://telegramplayground.github.io/pyrogram/search.html?q=",
        tail: "&check_keywords=yes&area=default",
        in_path: false,
        thumb: Some("https://github.com/pyrogram/artwork/raw/47b3e06/artwork/pyrogram-icon.png"),
    },
];

pub fn answer(query: &str) -> Answer {
    let component = encode_component(query);
    let form = component.replace("%20", "+");
    let results = ENGINES
        .iter()
        .map(|e| {
            let url = format!("{}{}{}", e.head, if e.in_path { &component } else { &form }, e.tail);
            let html = format!(
                "<b><a href=\"{}\">{}</a></b> \n<blockquote expandable>Search for {}</blockquote>",
                escape(&url),
                escape(e.label),
                escape(query)
            );
            let post = Post::new(html).preview(Preview::Url(url.clone()));
            let article =
                Article::new(e.id, e.label, Content::Text(post)).description(format!(" Search for {query} ")).url(url);
            match e.thumb {
                Some(thumb) => article.thumb(thumb),
                None => article,
            }
        })
        .collect();
    Answer { results, button: Some(BUTTON.to_owned()), next_offset: None }
}

/// Percent-encodes like JavaScript's `encodeURIComponent`: every UTF-8 byte except `A-Z a-z 0-9 - _ . ! ~ * ' ( )`.
pub fn encode_component(text: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(text.len());
    for &b in text.as_bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push('%');
            out.push(char::from(HEX[usize::from(b >> 4)]));
            out.push(char::from(HEX[usize::from(b & 0xf)]));
        }
    }
    out
}
