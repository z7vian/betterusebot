//! An inline answer as plain data: the results a provider gives for one query.

use super::screen::Button;

/// The start parameter of the button above every inline answer.
pub const START_PARAM: &str = "inline";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Preview {
    /// No link preview.
    Off,
    /// Telegram previews the first link in the text.
    Auto,
    /// A preview of this URL, which need not be in the text.
    Url(String),
    /// A preview of this image URL, large and above the text.
    Image(String),
}

/// A text message in Telegram HTML.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Post {
    pub html: String,
    pub preview: Preview,
}

impl Post {
    pub fn new(html: impl Into<String>) -> Post {
        Post { html: html.into(), preview: Preview::Off }
    }

    #[must_use]
    pub fn preview(mut self, preview: Preview) -> Post {
        self.preview = preview;
        self
    }
}

/// What choosing a result sends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content {
    Text(Post),
    Contact {
        phone: String,
        first_name: String,
    },
    /// A rich message that Telegram builds from HTML, or from Markdown when `markdown`.
    Rich {
        source: String,
        markdown: bool,
    },
    /// A photo by URL; the article's `thumb` is its preview.
    Photo {
        url: String,
        caption: Option<Post>,
    },
    /// A silent looping MP4 (Telegram shows it as a GIF); the article's `thumb` is its preview.
    Mpeg4Gif {
        url: String,
        width: u32,
        height: u32,
        caption: Option<Post>,
    },
    /// An MP4 video with sound; the article's `thumb` is its preview.
    Video {
        url: String,
        caption: Option<Post>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Article {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub url: Option<String>,
    pub thumb: Option<String>,
    pub content: Content,
    pub rows: Vec<Vec<Button>>,
}

impl Article {
    pub fn new(id: impl Into<String>, title: impl Into<String>, content: Content) -> Article {
        Article {
            id: id.into(),
            title: title.into(),
            description: None,
            url: None,
            thumb: None,
            content,
            rows: Vec::new(),
        }
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Article {
        self.description = Some(description.into());
        self
    }

    #[must_use]
    pub fn url(mut self, url: impl Into<String>) -> Article {
        self.url = Some(url.into());
        self
    }

    #[must_use]
    pub fn thumb(mut self, thumb: impl Into<String>) -> Article {
        self.thumb = Some(thumb.into());
        self
    }

    #[must_use]
    pub fn rows(mut self, rows: Vec<Vec<Button>>) -> Article {
        self.rows = rows;
        self
    }
}

/// One inline answer. `button` is the text of the button above the results, which opens the bot with
/// [`START_PARAM`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub results: Vec<Article>,
    pub button: Option<String>,
    pub next_offset: Option<String>,
}

/// Escapes text for Telegram HTML.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}
