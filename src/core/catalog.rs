//! The search categories and the providers in each, as `/settings` lists them.

/// A category's number, 1..=11, as it appears in callback data and inline queries.
pub type CategoryId = u8;

/// A provider's number. Unique only inside its category.
pub type ProviderId = u8;

pub struct Category {
    pub id: CategoryId,
    pub name: &'static str,
}

pub struct Provider {
    pub category: CategoryId,
    pub id: ProviderId,
    pub name: &'static str,
    pub about: &'static str,
}

/// In `/settings` order: three per row.
pub const CATEGORIES: &[Category] = &[
    Category { id: 1, name: "Comics" },
    Category { id: 2, name: "Videos" },
    Category { id: 3, name: "Books" },
    Category { id: 4, name: "Telegram" },
    Category { id: 5, name: "Memes" },
    Category { id: 6, name: "Search Engines" },
    Category { id: 7, name: "AI" },
    Category { id: 8, name: "Transliteration" },
    Category { id: 9, name: "Telegram Formatting" },
    Category { id: 10, name: "Dev" },
    Category { id: 11, name: "GiFs" },
];

const fn p(category: CategoryId, id: ProviderId, name: &'static str, about: &'static str) -> Provider {
    Provider { category, id, name, about }
}

/// In each category's menu order: two per row.
pub const PROVIDERS: &[Provider] = &[
    p(1, 23, "XKCD Comics", "Webcomics by Randall Munroe."),
    p(2, 7, "NetFlix", "Movies and series on Netflix."),
    p(2, 29, "Google Play Movies & TV", "Movies and TV shows on Google Play."),
    p(2, 56, "Vimeo", "Videos on Vimeo."),
    p(2, 62, "DailyMotion", "Videos on Dailymotion."),
    p(2, 74, "Book MY Show", "Movies and events on BookMyShow."),
    p(2, 84, "SONY LIV", "Shows on Sony LIV."),
    p(3, 14, "Audible", "Audiobooks and podcasts on Audible."),
    p(3, 30, "Play Books", "Ebooks and audiobooks on Google Play Books."),
    p(3, 33, "Kobo", "Ebooks and audiobooks on Kobo."),
    p(4, 4, "No SPOILERs Bot", "Post a spoiler that opens with a tap."),
    p(4, 16, "tg BOT API", "Search the Telegram Bot API reference."),
    p(4, 17, "tg MtProto API", "Search the Telegram MTProto API schema."),
    p(4, 36, "Utilities", "Small tools: dice, coin, hex, base64, tiny text and more."),
    p(4, 75, "TG Contacts", "Telegram support and volunteer accounts."),
    p(5, 39, "urban dictionary", "Slang words and phrases."),
    p(5, 52, "emojiepedia", "Emoji meanings."),
    p(5, 60, "know your meme", "Memes and where they came from."),
    p(6, 27, "Google Images", "Images from Google Search."),
    p(6, 28, "Play Store", "Apps and games on Google Play."),
    p(6, 64, "Google Site Search", "Google's Knowledge Graph."),
    p(6, 76, "App Store (Apple)", "Apps on Apple's App Store."),
    p(6, 81, "Let Me Bot", "Search links for 14 sites."),
    p(7, 1, "AI Generation", "AI tools."),
    p(8, 46, "✨ ENglish - MaLayalam", "English to Malayalam transliteration."),
    p(8, 47, "✨ ENglish - HIndi", "English to Hindi transliteration."),
    p(8, 48, "💀 ENglish - TAmil", "English to Tamil transliteration."),
    p(9, 1, "Render as MarkdownV2", "Send your text rendered as MarkdownV2."),
    p(9, 2, "Render as HTML", "Send your text rendered as HTML."),
    p(9, 3, "Render as Markdown (legacy mode)", "Send your text rendered as legacy Markdown."),
    p(9, 4, "Render as RichText HTML", "Send your text as a rich message from HTML."),
    p(9, 5, "Render as RichText Markdown", "Send your text as a rich message from Markdown."),
    p(9, 80, "TG-API DeeBUg Tools", "Tools for Telegram API developers."),
    p(10, 11, "C V E Search", "Search known security vulnerabilities."),
    p(10, 72, "dev TO", "Posts from the DEV Community."),
    p(11, 1, "coub v2", "Looped video clips on Coub."),
    p(11, 2, "coub Tracks", "Tracks on Coub."),
    p(11, 3, "coub Artists", "Artists on Coub."),
    p(11, 32, "coub", "Looped video clips on Coub."),
    p(11, 35, "GipHy", "GIFs from GIPHY."),
    p(11, 43, "Tenor", "GIFs from Tenor."),
    p(11, 44, "KLIPY", "GIFs, memes and clips from KLIPY."),
];

pub fn category(id: CategoryId) -> Option<&'static Category> {
    CATEGORIES.iter().find(|c| c.id == id)
}

pub fn provider(category: CategoryId, id: ProviderId) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|p| p.category == category && p.id == id)
}

pub fn providers(category: CategoryId) -> impl Iterator<Item = &'static Provider> {
    PROVIDERS.iter().filter(move |p| p.category == category)
}
