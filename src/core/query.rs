//! What an inline query asks for: `@bot [<category> [<provider>]] <query>`.

use super::catalog::{self, CategoryId, ProviderId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask<'q> {
    /// Empty query: the category list.
    Categories,
    /// Only a category number: that category's providers.
    Providers(CategoryId),
    /// A search with the provider the query names.
    Named { category: CategoryId, provider: ProviderId, text: &'q str },
    /// A search with the user's default provider.
    Default(&'q str),
}

pub fn parse(query: &str) -> Ask<'_> {
    let query = query.trim();
    if query.is_empty() {
        return Ask::Categories;
    }
    let (first, rest) = split_word(query);
    let Some(category) = first.parse().ok().filter(|&c| catalog::category(c).is_some()) else {
        return Ask::Default(query);
    };
    if rest.is_empty() {
        return Ask::Providers(category);
    }
    let (second, text) = split_word(rest);
    match second.parse().ok().filter(|&p| catalog::provider(category, p).is_some()) {
        Some(provider) => Ask::Named { category, provider, text },
        None => Ask::Default(query),
    }
}

/// The search words of a query: what a provider gets, without the numbers that pick it.
pub fn text(query: &str) -> &str {
    match parse(query) {
        Ask::Named { text, .. } | Ask::Default(text) => text,
        Ask::Categories | Ask::Providers(_) => "",
    }
}

fn split_word(s: &str) -> (&str, &str) {
    match s.split_once(char::is_whitespace) {
        Some((word, rest)) => (word, rest.trim_start()),
        None => (s, ""),
    }
}
