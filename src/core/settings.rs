//! The `/settings` menu: the category list, or one category's providers, with the user's choice marked.

use super::callback::Press;
use super::catalog::{self, CATEGORIES, CategoryId, ProviderId};
use super::screen::{Button, Screen, search_row};

/// The provider a user searches with when the query names none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub category: CategoryId,
    pub provider: ProviderId,
}

const HEAD: &str = "Your current settings are given below.\nYou can (try to) edit your settings by clicking on the \
                    buttons below.";
const FOOT: &str = "😎 choose which site you need to search 👇";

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
    Screen { text: format!("{HEAD}\n{FOOT}"), rows }
}

fn providers(choice: Option<Choice>, category: CategoryId, owner: i64) -> Screen {
    let list: Vec<_> = catalog::providers(category).collect();
    let about: Vec<String> = list.iter().map(|p| format!("{}: {}", p.name, p.about)).collect();
    let mut rows: Vec<Vec<Button>> = list
        .chunks(2)
        .map(|chunk| {
            chunk
                .iter()
                .map(|p| {
                    let chosen = choice == Some(Choice { category, provider: p.id });
                    let press = Press::Provider { category, provider: p.id, owner };
                    Button::callback(mark(chosen, "✅", p.name), press.encode())
                })
                .collect()
        })
        .collect();
    rows.push(vec![Button::callback("🔙 Go Back", Press::Category { category: None, owner }.encode())]);
    rows.push(search_row());
    Screen { text: format!("{HEAD}\n\n\n{}\n\n\n\n{FOOT}", about.join("\n\n")), rows }
}

fn mark(on: bool, sign: &str, name: &str) -> String {
    if on { format!("{sign} {name}") } else { name.to_owned() }
}
