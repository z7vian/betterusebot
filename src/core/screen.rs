//! A message the bot shows, as plain data: its text, its link preview and its inline keyboard.

use super::answer::Preview;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Plain,
    Primary,
    Success,
    Danger,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Callback(String),
    Url(String),
    /// Puts `@bot <query>` in the input field: of this chat when `here`, else of a chat the user picks.
    SwitchInline {
        query: String,
        here: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    pub text: String,
    pub style: Style,
    pub action: Action,
}

impl Button {
    pub fn callback(text: impl Into<String>, data: impl Into<String>) -> Button {
        Button { text: text.into(), style: Style::Primary, action: Action::Callback(data.into()) }
    }

    pub fn url(text: impl Into<String>, url: impl Into<String>) -> Button {
        Button { text: text.into(), style: Style::Plain, action: Action::Url(url.into()) }
    }

    pub fn switch_inline(text: impl Into<String>, here: bool) -> Button {
        let style = if here { Style::Danger } else { Style::Plain };
        Button { text: text.into(), style, action: Action::SwitchInline { query: String::new(), here } }
    }

    #[must_use]
    pub fn styled(mut self, style: Style) -> Button {
        self.style = style;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screen {
    pub text: String,
    pub preview: Preview,
    pub rows: Vec<Vec<Button>>,
}

/// The 🔍 (this chat) and 🌐 (another chat) row under most screens.
pub fn search_row() -> Vec<Button> {
    vec![Button::switch_inline("🔍", true), Button::switch_inline("🌐", false)]
}
