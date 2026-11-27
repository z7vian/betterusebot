//! The private-chat menu: which menu a message gets, its buttons and their callback data, and the texts the buttons
//! put in its place.

use super::answer::escape;
use super::created;
use super::fileid;
use super::formatting;
use super::screen::{Button, Style};

/// The text of every menu.
pub const MENU: &str = "please select appropriate option";

const FILE_HEADER: &str = "<a href=\"https://github.com/dcdunkan/deno-tg-file-id/\">ᴬ ˢᶦᵐᵖˡᵉ ᴰᵉⁿᵒ ᵐᵒᵈᵘˡᵉ ᵗᵒ \
ᵈᵉᶜᵒᵈᵉ ᶠᶦˡᵉ_ᶦᵈ ᵃⁿᵈ ᶠᶦˡᵉ_ᵘⁿᶦᑫᵘᵉ_ᶦᵈ ᵒᶠ ᴮᵒᵗ ᴬᴾᴵ ᵘᵖᵈᵃᵗᵉˢ ᵗᵒ ᵍᵉᵗ ᵐᵒʳᵉ ᶦⁿᶠᵒʳᵐᵃᵗᶦᵒⁿ ᵒᶠ ᵀᵉˡᵉᵍʳᵃᵐ ᶠᶦˡᵉˢ</a>";
const FILE_ID_LANGUAGE: &str = "FILE_ID (dcdunkan/deno-tg-file-id)";
const FILE_UNIQUE_ID_LANGUAGE: &str = "FILE_UNIQUE_ID (dcdunkan/deno-tg-file-id)";
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
/// The longest text a callback answer may carry.
const ALERT_CHARS: usize = 200;
const EMPTY: &str = "Message text is empty";

const DECODE: &str = "dcdunkan/deno-tg-file-id";
const DC_INFO: &str = "mtpUPloadDT";
const RESIZE: &str = "resize";
const LIVE_PHOTO: &str = "create-live-photo-1";
const READ: &str = "vTelegraPhBot_readAbb";

/// Which menu a message gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    /// Text, a forward or an unknown command.
    Text,
    /// Text that is a single web link.
    Url,
    Photo,
    /// A document, video, animation or video note.
    Document,
    /// A voice note, audio file or sticker.
    Voice,
}

/// What a render button turns the source text into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Render {
    MarkdownV2,
    Html,
    Markdown,
    RichMarkdown,
    RichHtml,
}

/// An output size of the Resize menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// Exactly this many pixels.
    Exact { width: u32, height: u32 },
    /// The source's width and a height of `width × b / a`.
    Ratio { a: u32, b: u32 },
}

/// The Resize menu's sizes and their labels, in button order.
pub const SIZES: [(&str, Size); 4] = [
    ("BotFather Description Photo", Size::Exact { width: 640, height: 360 }),
    ("YouTuBe Banner", Size::Ratio { a: 16, b: 9 }),
    ("FB square", Size::Ratio { a: 1, b: 1 }),
    ("IG reels", Size::Ratio { a: 9, b: 16 }),
];

impl Size {
    pub fn encode(self) -> String {
        match self {
            Size::Exact { width, height } => format!("{RESIZE}#{width}#{height}"),
            Size::Ratio { a, b } => format!("{RESIZE}%{a}%{b}"),
        }
    }
}

/// The output size for a source of `width` × `height` pixels. A ratio keeps the width; the height is rounded and at
/// least 1.
pub fn target(size: Size, width: u32, _height: u32) -> (u32, u32) {
    match size {
        Size::Exact { width, height } => (width, height),
        Size::Ratio { a, b } => {
            let a = u64::from(a.max(1));
            let rounded = (u64::from(width) * u64::from(b) * 2 + a) / (2 * a);
            (width, u32::try_from(rounded).unwrap_or(u32::MAX).max(1))
        }
    }
}

/// A button of the menu, by its callback data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Decode,
    Render(Render),
    DcInfo,
    /// Shows the sizes.
    Resize,
    Size(Size),
    LivePhoto,
    /// `READ / PREvIEW`.
    Read,
}

impl Choice {
    pub fn encode(self) -> String {
        match self {
            Choice::Decode => DECODE.to_owned(),
            Choice::Render(render) => render_data(render).to_owned(),
            Choice::DcInfo => DC_INFO.to_owned(),
            Choice::Resize => RESIZE.to_owned(),
            Choice::Size(size) => size.encode(),
            Choice::LivePhoto => LIVE_PHOTO.to_owned(),
            Choice::Read => READ.to_owned(),
        }
    }

    /// Reads the data of a menu button; only the sizes the menu offers are taken.
    pub fn decode(data: &str) -> Option<Choice> {
        let choice = match data {
            DECODE => Choice::Decode,
            DC_INFO => Choice::DcInfo,
            RESIZE => Choice::Resize,
            LIVE_PHOTO => Choice::LivePhoto,
            READ => Choice::Read,
            "fmt_MDv2" => Choice::Render(Render::MarkdownV2),
            "fmt_HTML" => Choice::Render(Render::Html),
            "fmt_MD" => Choice::Render(Render::Markdown),
            "fmt_rtMD" => Choice::Render(Render::RichMarkdown),
            "fmt_rtHTML" => Choice::Render(Render::RichHtml),
            _ => return SIZES.iter().find(|(_, size)| size.encode() == data).map(|&(_, size)| Choice::Size(size)),
        };
        Some(choice)
    }
}

fn render_data(render: Render) -> &'static str {
    match render {
        Render::MarkdownV2 => "fmt_MDv2",
        Render::Html => "fmt_HTML",
        Render::Markdown => "fmt_MD",
        Render::RichMarkdown => "fmt_rtMD",
        Render::RichHtml => "fmt_rtHTML",
    }
}

fn button(text: &str, choice: Choice) -> Button {
    Button::callback(text, choice.encode()).styled(Style::Plain)
}

/// The menu for a text: [`Menu::Url`] when the trimmed text is one `http(s)` link, else [`Menu::Text`].
pub fn text_menu(text: &str) -> Menu {
    if is_url(text) { Menu::Url } else { Menu::Text }
}

/// One `http://` or `https://` link with a host and nothing around it but whitespace.
pub fn is_url(text: &str) -> bool {
    let text = text.trim();
    let rest = text.strip_prefix("https://").or_else(|| text.strip_prefix("http://"));
    rest.is_some_and(|rest| {
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        !host.is_empty() && !rest.chars().any(char::is_whitespace)
    })
}

/// The keyboard of a menu.
pub fn rows(menu: Menu) -> Vec<Vec<Button>> {
    let decode = || vec![button("decode tg_file_id", Choice::Decode)];
    let dc_info = || vec![button("Get DC ID information", Choice::DcInfo)];
    let resize = || vec![button("\u{2702}\u{fe0f} Resize \u{274e}", Choice::Resize)];
    match menu {
        Menu::Text => text_rows(false),
        Menu::Url => text_rows(true),
        Menu::Photo => {
            vec![dc_info(), decode(), resize(), vec![button("Create Live Photo", Choice::LivePhoto)]]
        }
        Menu::Document => vec![dc_info(), decode(), resize()],
        Menu::Voice => vec![dc_info(), decode()],
    }
}

fn text_rows(url: bool) -> Vec<Vec<Button>> {
    let render = |text: &str, render: Render| button(text, Choice::Render(render));
    let mut rows = vec![vec![button("decode tg_file_id", Choice::Decode)]];
    if url {
        rows.push(vec![button("READ / PREvIEW", Choice::Read)]);
    }
    rows.push(vec![render("Render as MarkdownV2", Render::MarkdownV2), render("Render as HTML", Render::Html)]);
    rows.push(vec![render("Render as Markdown (legacy mode)", Render::Markdown)]);
    rows.push(vec![
        render("Format as RichText Markdown", Render::RichMarkdown),
        render("Format as RichText HTML", Render::RichHtml),
    ]);
    rows
}

/// The Resize menu's keyboard: two sizes a row.
pub fn size_rows() -> Vec<Vec<Button>> {
    SIZES.chunks(2).map(|row| row.iter().map(|&(text, size)| button(text, Choice::Size(size))).collect()).collect()
}

/// What a render button does with the source text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rendered {
    /// Telegram HTML to put in the menu message.
    Html(String),
    /// The source as a rich message, in Markdown or HTML.
    Rich { source: String, markdown: bool },
    /// The alert the Bot API's error gives.
    Refused(String),
}

pub fn render(render: Render, source: &str) -> Rendered {
    let html = match render {
        Render::MarkdownV2 => formatting::markdown_v2(source),
        Render::Html => formatting::check_html(source).map(|()| source.to_owned()),
        Render::Markdown => formatting::markdown(source),
        Render::RichMarkdown => return Rendered::Rich { source: source.to_owned(), markdown: true },
        Render::RichHtml => return Rendered::Rich { source: source.to_owned(), markdown: false },
    };
    html.map_or_else(|error| Rendered::Refused(alert(&error)), Rendered::Html)
}

/// The Bot API's error for a text it cannot send, cut to what an alert holds.
pub fn alert(error: &str) -> String {
    let full = if error == EMPTY {
        "400 Bad Request: message text is empty".to_owned()
    } else {
        format!("400 Bad Request: can't parse entities: {error}")
    };
    full.chars().take(ALERT_CHARS).collect()
}

/// `decode tg_file_id` on a text: the decoded id, or the error with the text.
pub fn decode_text(text: &str) -> String {
    match fileid::decode_file_id(text) {
        Some(file) => format!("{FILE_HEADER}\n\n {}", pre(FILE_ID_LANGUAGE, &escape(&file.json(text)))),
        None => decode_error(text),
    }
}

/// `decode tg_file_id` on media: its `file_id` and its `file_unique_id`, each decoded.
pub fn decode_media(file_id: &str, file_unique_id: &str) -> String {
    let Some(file) = fileid::decode_file_id(file_id) else {
        return decode_error(file_id);
    };
    let unique = fileid::decode_file_unique_id(file_unique_id).map_or_else(
        || {
            format!(
                "<b>error while decodeing TG File UNIQUE IDentifier</b> {}",
                pre(FILE_UNIQUE_ID_LANGUAGE, &escape(file_unique_id))
            )
        },
        |unique| pre(FILE_UNIQUE_ID_LANGUAGE, &escape(&unique.json(file_unique_id))),
    );
    format!("{FILE_HEADER}\n\n {}\n\n {unique}", pre(FILE_ID_LANGUAGE, &escape(&file.json(file_id))))
}

fn decode_error(text: &str) -> String {
    format!("{FILE_HEADER}\n\n<b>error while decodeing TG File IDentifier</b> {}", pre(FILE_ID_LANGUAGE, &escape(text)))
}

fn pre(language: &str, html: &str) -> String {
    format!("<pre><code class=\"language-{language}\">{html}</code></pre>")
}

/// `Get DC ID information`: the data center of a file and when it was uploaded.
pub fn dc_info(dc_id: u32, uploaded: i64) -> String {
    format!("<b>DC ID</b>: <code>{dc_id}</code>\n<b>Uploaded On</b>: <code>{}</code>", upload_date(uploaded))
}

/// `26 November 2026 at 16:52:26 UTC` for a unix time.
pub fn upload_date(unix: i64) -> String {
    let (days, seconds) = (unix.div_euclid(86_400), unix.rem_euclid(86_400));
    let (year, month, day) = created::civil_from_days(days);
    let month = MONTHS[usize::try_from(month - 1).unwrap_or(0)];
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    format!("{day} {month} {year} at {hours:02}:{minutes:02}:{seconds:02} UTC")
}
