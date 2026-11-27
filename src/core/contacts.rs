//! TG Contacts (category 4, provider 75): Telegram's support and volunteer accounts as contact cards.

use super::answer::{Answer, Article, Content};

pub const BUTTON: &str = "Enter a Search Term and Select your requrired Search Provider";

/// Phone number and name, in the order they are listed.
const CONTACTS: &[(&str, &str)] = &[
    ("+424314159", "Bot Support"),
    ("+4242", "Translation Team"),
    ("+42454321", "Telegram Auditions"),
    ("+424796", "Old | Saudi Arabia"),
    ("+42400", "General | English"),
    ("+42410", "North America"),
    ("+42431", "Netherlands"),
    ("+42434", "Spain"),
    ("+42439", "Italy"),
    ("+42449", "Germany"),
    ("+42450", "Latin America"),
    ("+42452", "Mexico"),
    ("+42455", "Brazil"),
    ("+42460", "Southeast Asia"),
    ("+42470", "Russia"),
    ("+42479", "Uzbekistan"),
    ("+42482", "Korea"),
    ("+42490", "India"),
    ("+42496", "Saudi Arabia"),
    ("+42497", "General | Arabic"),
    ("+42498", "Iran"),
    ("+4243333", "Test Feedback for @tgCaLLs"),
];

pub fn answer() -> Answer {
    let results = CONTACTS
        .iter()
        .map(|&(phone, name)| {
            let content = Content::Contact { phone: phone.to_owned(), first_name: name.to_owned() };
            let article = Article::new(phone, name, content);
            if phone == "+424314159" { article.description("@BotSupport") } else { article }
        })
        .collect();
    Answer { results, button: Some(BUTTON.to_owned()), next_offset: None }
}
