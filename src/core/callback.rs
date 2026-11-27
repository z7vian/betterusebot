//! Callback data of the `/settings` buttons. Each carries the id of the user whose menu it is, because a menu
//! posted through inline mode can be pressed by anyone in the chat.

use super::catalog::{CategoryId, ProviderId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// Open a category's providers; `None` goes back to the category list.
    Category { category: Option<CategoryId>, owner: i64 },
    /// Make a provider the default.
    Provider { category: CategoryId, provider: ProviderId, owner: i64 },
}

impl Press {
    pub fn owner(self) -> i64 {
        match self {
            Press::Category { owner, .. } | Press::Provider { owner, .. } => owner,
        }
    }

    pub fn encode(self) -> String {
        match self {
            Press::Category { category, owner } => format!("jms:{}:{owner}", category.unwrap_or(0)),
            Press::Provider { category, provider, owner } => format!("jmf:{provider}:{category}:{owner}"),
        }
    }

    pub fn decode(data: &str) -> Option<Press> {
        let mut parts = data.split(':');
        let press = match parts.next()? {
            "jms" => {
                let category = parts.next()?.parse().ok()?;
                let owner = parts.next()?.parse().ok()?;
                Press::Category { category: (category != 0).then_some(category), owner }
            }
            "jmf" => {
                let provider = parts.next()?.parse().ok()?;
                let category = parts.next()?.parse().ok()?;
                let owner = parts.next()?.parse().ok()?;
                Press::Provider { category, provider, owner }
            }
            _ => return None,
        };
        parts.next().is_none().then_some(press)
    }
}
