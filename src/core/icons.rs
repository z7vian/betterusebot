//! Result thumbnails and link-preview images. The bot's own images are files on the `icons` branch of the
//! repository; logos their owners publish are linked where they publish them.

use super::catalog::{CategoryId, ProviderId};

/// The URL of a file on the `icons` branch.
macro_rules! own {
    ($file:literal) => {
        concat!("https://raw.githubusercontent.com/z7vian/betterusebot/icons/", $file)
    };
}

pub const HELP: &str = own!("preview-help.jpg");
pub const SETTINGS: &str = own!("preview-settings.jpg");

pub const CATEGORY_COMICS: &str = own!("category-comics.jpg");
pub const CATEGORY_VIDEOS: &str = own!("category-videos.jpg");
pub const CATEGORY_BOOKS: &str = own!("category-books.jpg");
pub const CATEGORY_TELEGRAM: &str = own!("category-telegram.jpg");
pub const CATEGORY_MEMES: &str = own!("category-memes.jpg");
pub const CATEGORY_SEARCH: &str = own!("category-search.jpg");
pub const CATEGORY_AI: &str = own!("category-ai.jpg");
pub const CATEGORY_TRANSLITERATION: &str = own!("category-transliteration.jpg");
pub const CATEGORY_DEV: &str = own!("category-dev.png");
pub const CATEGORY_GIFS: &str = own!("category-gifs.jpg");

pub const XKCD: &str = own!("provider-xkcd.png");
pub const NETFLIX: &str = own!("provider-netflix.jpg");
pub const PLAY_MOVIES: &str = own!("provider-playmovies.png");
pub const VIMEO: &str = own!("provider-vimeo.jpg");
pub const DAILYMOTION: &str = own!("provider-dailymotion.jpg");
pub const BOOKMYSHOW: &str = own!("provider-bookmyshow.jpg");
pub const SONYLIV: &str = "https://upload.wikimedia.org/wikipedia/commons/f/f7/SonyLIV_2020.png";
pub const BOT_API: &str = "https://telegram.org/img/tl_card_destruct.gif";
pub const MTPROTO: &str = "https://telegram.org/img/tl_card_build.gif";
pub const CONTACTS: &str = "https://telegram.org/img/tl_card_coordinate.gif";
pub const SPOILER: &str = own!("spoiler.jpg");

pub const GOOGLE: &str = own!("google.jpg");
pub const DUCKDUCKGO: &str = own!("duckduckgo.jpg");
pub const BING: &str = own!("bing.jpg");
pub const STARTPAGE: &str =
    "https://play-lh.googleusercontent.com/gi88CWE9V2iacwlr3yimBdwgYGRn6dyek_I6tNl6kUtBMkX9zgijfK5xW44Aq9GAg5yG";
pub const YOUTUBE: &str = "https://upload.wikimedia.org/wikipedia/commons/e/ef/Youtube_logo.png";
pub const ECOSIA: &str =
    "https://play-lh.googleusercontent.com/_nuyeEgn6In53vmNpgZkj2nVyR26CPZe3QxKOIk1jWVqwkt4WGWo6m4k4CGNS_3C7Og";
pub const WIKIPEDIA: &str = own!("wikipedia.jpg");
pub const URBAN_DICTIONARY: &str = own!("urban-dictionary.jpg");
pub const LMGTFY: &str = own!("lmgtfy.jpg");
pub const AMAZON: &str = "https://upload.wikimedia.org/wikipedia/commons/d/de/Amazon_icon.png";
pub const TELETHON: &str = "https://github.com/LonamiWebs/Telethon/raw/6ab8571/logo.svg";
pub const PYROGRAM: &str = "https://github.com/pyrogram/artwork/raw/47b3e06/artwork/pyrogram-icon.png";

pub const DICE: &str = own!("dice.jpg");
pub const DART: &str = own!("dart.jpg");
pub const STICKER_SET: &str = own!("sticker-set.jpg");
pub const MORSE: &str = own!("morse.jpg");
pub const PUBLIC_STUFF: &str = own!("public-stuff.jpg");
pub const CREATION_DATE: &str = own!("creation-date.jpg");
pub const FILE_ID: &str = own!("file-id.jpg");
pub const FILE_UNIQUE_ID: &str = own!("file-unique-id.jpg");
pub const COLOUR_RED: &str = own!("colour-red.png");
pub const COLOUR_ORANGE: &str = own!("colour-orange.png");
pub const COLOUR_VIOLET: &str = own!("colour-violet.png");
pub const COLOUR_GREEN: &str = own!("colour-green.png");
pub const COLOUR_CYAN: &str = own!("colour-cyan.png");
pub const COLOUR_BLUE: &str = own!("colour-blue.png");
pub const COLOUR_PINK: &str = own!("colour-pink.png");

pub const MARKDOWN: &str = own!("markdown.png");
pub const HTML: &str = own!("html.jpg");

pub const AI_TEXT: &str = own!("ai-text.png");
pub const AI_IMAGE: &str = own!("ai-image.png");

/// The thumbnail of a category in the inline category list. Telegram Formatting shares Telegram's.
pub fn category(id: CategoryId) -> Option<&'static str> {
    Some(match id {
        1 => CATEGORY_COMICS,
        2 => CATEGORY_VIDEOS,
        3 => CATEGORY_BOOKS,
        4 | 9 => CATEGORY_TELEGRAM,
        5 => CATEGORY_MEMES,
        6 => CATEGORY_SEARCH,
        7 => CATEGORY_AI,
        8 => CATEGORY_TRANSLITERATION,
        10 => CATEGORY_DEV,
        11 => CATEGORY_GIFS,
        _ => return None,
    })
}

/// The thumbnail of a provider in the inline provider list.
pub fn provider(category: CategoryId, id: ProviderId) -> Option<&'static str> {
    Some(match (category, id) {
        (1, 23) => XKCD,
        (2, 7) => NETFLIX,
        (2, 29) => PLAY_MOVIES,
        (2, 56) => VIMEO,
        (2, 62) => DAILYMOTION,
        (2, 74) => BOOKMYSHOW,
        (2, 84) => SONYLIV,
        (4, 4) => SPOILER,
        (4, 16) => BOT_API,
        (4, 17) => MTPROTO,
        (4, 36) => LMGTFY,
        (4, 75) => CONTACTS,
        _ => return None,
    })
}
