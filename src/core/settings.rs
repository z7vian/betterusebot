//! The `/settings` menu: the category list, or one category's providers, with the user's choice marked. Inline
//! mode offers the same menu as results.

use super::answer::{Answer, Article, Content, Post, Preview, escape};
use super::callback::Press;
use super::catalog::{self, CATEGORIES, CategoryId, ProviderId};
use super::icons;
use super::screen::{Button, Screen, Style, search_row};

/// The provider a user searches with when the query names none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub category: CategoryId,
    pub provider: ProviderId,
}

/// The provider of a user who never chose one.
pub const DEFAULT: Choice = Choice { category: 4, provider: 36 };

/// Toast for opening a category or going back.
pub const WAIT: &str = "🧠 Please Wait";
/// Toast for choosing a provider.
pub const UPDATED: &str = "🏆 Updated Settings";
/// Alert for a press on someone else's menu.
pub const NOT_YOURS: &str = "🏆 this is 🧠 NOT 😍 for you 🫢";

const HEAD: &str = "<b>Your current settings</b> are given below.\nYou can <i>(try to)</i> edit your settings by \
                    <code>clicking</code> on the buttons below.";
const FOOT: &str = "<b><u>😎 choose which site you need to search 👇</u></b>";

/// The menu `owner` sees: the category list when `open` is `None`, else that category's providers.
pub fn menu(choice: Option<Choice>, open: Option<CategoryId>, owner: i64) -> Screen {
    match open.and_then(catalog::category) {
        None => categories(choice, owner),
        Some(category) => providers(choice, category.id, owner),
    }
}

fn categories(choice: Option<Choice>, owner: i64) -> Screen {
    let mut rows: Vec<Vec<Button>> = CATEGORIES
        .chunks(3)
        .map(|chunk| {
            chunk
                .iter()
                .map(|c| {
                    let text = mark(choice.is_some_and(|ch| ch.category == c.id), "👉", c.name);
                    Button::callback(text, Press::Category { category: Some(c.id), owner }.encode())
                })
                .collect()
        })
        .collect();
    rows.push(search_row());
    Screen { text: format!("{HEAD}\n{FOOT}"), preview: preview(), rows }
}

fn providers(choice: Option<Choice>, category: CategoryId, owner: i64) -> Screen {
    let list: Vec<_> = catalog::providers(category).collect();
    let mut about = String::new();
    for p in &list {
        about.push_str("<b><u>");
        about.push_str(&escape(p.name));
        about.push_str("</u></b>: <i>");
        about.push_str(&escape(p.about));
        about.push_str("</i>\n\n");
    }
    let mut rows: Vec<Vec<Button>> = list
        .chunks(2)
        .map(|chunk| {
            chunk
                .iter()
                .map(|p| {
                    let chosen = choice == Some(Choice { category, provider: p.id });
                    let press = Press::Provider { category, provider: p.id, owner };
                    Button::callback(mark(chosen, "✅", p.name), press.encode()).styled(Style::Success)
                })
                .collect()
        })
        .collect();
    let back = Button::callback("🔙 Go Back", Press::Category { category: None, owner }.encode()).styled(Style::Plain);
    rows.push(vec![back]);
    rows.push(search_row());
    let text = format!("{HEAD}\n\n<blockquote expandable>\n{about}\n</blockquote>\n{FOOT}");
    Screen { text, preview: preview(), rows }
}

fn preview() -> Preview {
    Preview::Image(icons::SETTINGS.to_owned())
}

fn mark(on: bool, sign: &str, name: &str) -> String {
    if on { format!("{sign} {name}") } else { name.to_owned() }
}

/// The inline answer to an empty query: one result per category, each posting the category list.
pub fn categories_answer(choice: Option<Choice>, owner: i64) -> Answer {
    let screen = categories(choice, owner);
    let results = CATEGORIES
        .iter()
        .map(|c| {
            let sign = if choice.is_some_and(|ch| ch.category == c.id) { "👉 " } else { "" };
            let article = Article::new(format!("SM {} ", c.id), format!("{sign} {}", c.name), posted(&screen))
                .description(format!("Type {} <your query> (do not click here)", c.id))
                .rows(screen.rows.clone());
            match icons::category(c.id) {
                Some(icon) => article.thumb(icon),
                None => article,
            }
        })
        .collect();
    Answer { results, button: Some("enter 'something' to Get Started".to_owned()), next_offset: None }
}

/// The inline answer to a lone category number: one result per provider in it, each posting the category list.
pub fn providers_answer(choice: Option<Choice>, category: CategoryId, owner: i64) -> Answer {
    let Some(cat) = catalog::category(category) else {
        return categories_answer(choice, owner);
    };
    let screen = categories(choice, owner);
    let cat_sign = if choice.is_some_and(|ch| ch.category == category) { "👉 " } else { "" };
    let results = catalog::providers(category)
        .map(|p| {
            let sign = if choice == Some(Choice { category, provider: p.id }) { "✅ " } else { "" };
            let title = format!("{cat_sign} {} {sign} {}", cat.name, p.name);
            let article = Article::new(format!("SJ {category} {} ", p.id), title, posted(&screen))
                .description(format!("Type {category} {} <your query> (do not click here)", p.id))
                .rows(screen.rows.clone());
            match icons::provider(category, p.id) {
                Some(icon) => article.thumb(icon),
                None => article,
            }
        })
        .collect();
    Answer { results, button: Some(format!("{}:  Enter Query", cat.name)), next_offset: None }
}

/// The inline answer of a provider this bot does not search yet.
pub fn unavailable(category: CategoryId, provider: ProviderId) -> Answer {
    let name = catalog::provider(category, provider).map_or("This provider", |p| p.name);
    Answer { button: Some(format!("{name}: not available yet")), ..Answer::default() }
}

fn posted(screen: &Screen) -> Content {
    Content::Text(Post::new(screen.text.clone()))
}
