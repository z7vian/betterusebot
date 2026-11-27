use betterusebot::core::fileid::{self, Location, Source, UniqueLocation};
use betterusebot::core::private::{self, Choice, Menu, Render, Rendered, SIZES, Size};
use betterusebot::core::screen::{Action, Button, Style};

const VOICE: &str = "AwACAgQAAxkBAAEE3SZgO-PbHlWtxRt5cPWvXlGRWHXM3AACuwgAAj0d4FF_jv-i_-7iQR4E";
const PHOTO: &str =
    "AgACAgQAAxkBAAEE3SJgO-GfzTTuFpKFCl4JYBFqpugg6gAC6bYxGzqI4FEpgFjCLHbVHA-lgCddAAMBAAMCAAN4AAM2rwUAAR4E";
const PROFILE_SMALL: &str = "AQADBAADwawxGxMjtgcACDvytxsABAIAAxMjtgcABPqM9f80seQ8I7wHAAEeBA";
const PROFILE_BIG: &str = "AQADBAADwawxGxMjtgcACDvytxsABAMAAxMjtgcABPqM9f80seQ8JbwHAAEeBA";
const SET_THUMB: &str = "AAQEABPWoT0jXQADBAADDwADyPrsE2HR5gsnLl4rPkYAAh4E";
/// A photo id in the layout vaegram writes: sub-version 30, volume id 0, thumbnail source, size `y`, local id 0.
const VAEGRAM_PHOTO: &str = "AgACAgIAAwUBAgMEBQACBwAHCAAPAQADAgADeQAHHgQ";
/// A version 2 web-location video id.
const WEB: &str = "BAACAQEAAxlodHRwczovL2V4YW1wbGUuY29tL2EuanBnAAJjAAcC";
const HEADER: &str = "<a href=\"https://github.com/dcdunkan/deno-tg-file-id/\">ᴬ ˢᶦᵐᵖˡᵉ ᴰᵉⁿᵒ ᵐᵒᵈᵘˡᵉ ᵗᵒ ᵈᵉᶜᵒᵈᵉ ᶠᶦˡᵉ_ᶦᵈ \
ᵃⁿᵈ ᶠᶦˡᵉ_ᵘⁿᶦᑫᵘᵉ_ᶦᵈ ᵒᶠ ᴮᵒᵗ ᴬᴾᴵ ᵘᵖᵈᵃᵗᵉˢ ᵗᵒ ᵍᵉᵗ ᵐᵒʳᵉ ᶦⁿᶠᵒʳᵐᵃᵗᶦᵒⁿ ᵒᶠ ᵀᵉˡᵉᵍʳᵃᵐ ᶠᶦˡᵉˢ</a>";

fn buttons(rows: &[Vec<Button>]) -> Vec<Vec<(&str, &str)>> {
    rows.iter()
        .map(|row| {
            row.iter()
                .map(|b| {
                    assert_eq!(b.style, Style::Plain, "{}", b.text);
                    match &b.action {
                        Action::Callback(data) => (b.text.as_str(), data.as_str()),
                        other => panic!("callback expected, got {other:?}"),
                    }
                })
                .collect()
        })
        .collect()
}

fn unescape(html: &str) -> String {
    html.replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

#[test]
fn texts_get_the_text_menu_and_single_links_the_link_menu() {
    for text in ["hello", "@durov", "AgACAgUAAxkBAAIBY2Zx", "/getapi", "/paste hello", "http://", "https:// x"] {
        assert_eq!(private::text_menu(text), Menu::Text, "{text}");
    }
    assert_eq!(private::text_menu("Mock post for a forward test. https://example.com"), Menu::Text);
    for text in ["https://telegra.ph/Some-Page-11-27", "https://t.me/durov/1", "  http://example.com?q=1 \n"] {
        assert_eq!(private::text_menu(text), Menu::Url, "{text}");
    }
}

#[test]
fn menus_match_the_original_rows() {
    let decode = ("decode tg_file_id", "dcdunkan/deno-tg-file-id");
    let renders = vec![
        vec![("Render as MarkdownV2", "fmt_MDv2"), ("Render as HTML", "fmt_HTML")],
        vec![("Render as Markdown (legacy mode)", "fmt_MD")],
        vec![("Format as RichText Markdown", "fmt_rtMD"), ("Format as RichText HTML", "fmt_rtHTML")],
    ];
    let mut text = vec![vec![decode]];
    text.extend(renders.iter().cloned());
    assert_eq!(buttons(&private::rows(Menu::Text)), text);

    let mut url = vec![vec![decode], vec![("READ / PREvIEW", "vTelegraPhBot_readAbb")]];
    url.extend(renders);
    assert_eq!(buttons(&private::rows(Menu::Url)), url);

    let dc = ("Get DC ID information", "mtpUPloadDT");
    let resize = ("\u{2702}\u{fe0f} Resize \u{274e}", "resize");
    let live = ("Create Live Photo", "create-live-photo-1");
    assert_eq!(buttons(&private::rows(Menu::Photo)), vec![vec![dc], vec![decode], vec![resize], vec![live]]);
    assert_eq!(buttons(&private::rows(Menu::Document)), vec![vec![dc], vec![decode], vec![resize]]);
    assert_eq!(buttons(&private::rows(Menu::Voice)), vec![vec![dc], vec![decode]]);
    assert_eq!(private::MENU, "please select appropriate option");
}

#[test]
fn size_menu_has_the_four_sizes() {
    assert_eq!(
        buttons(&private::size_rows()),
        vec![
            vec![("BotFather Description Photo", "resize#640#360"), ("YouTuBe Banner", "resize%16%9")],
            vec![("FB square", "resize%1%1"), ("IG reels", "resize%9%16")],
        ]
    );
}

#[test]
fn callback_data_round_trips() {
    let mut all = vec![
        Choice::Decode,
        Choice::DcInfo,
        Choice::Resize,
        Choice::LivePhoto,
        Choice::Read,
        Choice::Render(Render::MarkdownV2),
        Choice::Render(Render::Html),
        Choice::Render(Render::Markdown),
        Choice::Render(Render::RichMarkdown),
        Choice::Render(Render::RichHtml),
    ];
    all.extend(SIZES.iter().map(|&(_, size)| Choice::Size(size)));
    for choice in all {
        assert_eq!(Choice::decode(&choice.encode()), Some(choice), "{choice:?}");
    }
    for data in ["resize#1#1", "resize%2%1", "resize#640#360#1", "fmt_md", "", "jms:0:1"] {
        assert_eq!(Choice::decode(data), None, "{data}");
    }
}

#[test]
fn targets_keep_the_width_for_ratios() {
    assert_eq!(private::target(Size::Exact { width: 640, height: 360 }, 1, 1), (640, 360));
    assert_eq!(private::target(Size::Ratio { a: 16, b: 9 }, 1, 1), (1, 1));
    assert_eq!(private::target(Size::Ratio { a: 1, b: 1 }, 1, 1), (1, 1));
    assert_eq!(private::target(Size::Ratio { a: 9, b: 16 }, 1, 1), (1, 2));
    assert_eq!(private::target(Size::Ratio { a: 16, b: 9 }, 1920, 7), (1920, 1080));
    assert_eq!(private::target(Size::Ratio { a: 9, b: 16 }, 1080, 7), (1080, 1920));
    assert_eq!(private::target(Size::Ratio { a: 16, b: 9 }, 0, 0), (0, 1));
}

#[test]
fn renders_follow_the_bot_api() {
    let source = "*bold* _it_ <b>x</b> hello";
    assert_eq!(
        private::render(Render::MarkdownV2, source),
        Rendered::Refused(
            "400 Bad Request: can't parse entities: Character '>' is reserved and must be escaped with the \
             preceding '\\'"
                .to_owned()
        )
    );
    assert_eq!(private::render(Render::Html, source), Rendered::Html(source.to_owned()));
    let Rendered::Html(legacy) = private::render(Render::Markdown, source) else { panic!("legacy renders") };
    assert!(legacy.starts_with("<b>bold</b> <i>it</i> "), "{legacy}");
    assert_eq!(
        private::render(Render::RichMarkdown, source),
        Rendered::Rich { source: source.to_owned(), markdown: true }
    );
    assert_eq!(
        private::render(Render::RichHtml, source),
        Rendered::Rich { source: source.to_owned(), markdown: false }
    );
    assert_eq!(private::render(Render::MarkdownV2, "*bold*"), Rendered::Html("<b>bold</b>".to_owned()));
    let Rendered::Refused(alert) = private::render(Render::Html, "<u>x") else { panic!("bad HTML refused") };
    assert!(alert.starts_with("400 Bad Request: can't parse entities: "), "{alert}");
}

#[test]
fn alerts_carry_the_bot_api_error() {
    assert_eq!(private::alert("Message text is empty"), "400 Bad Request: message text is empty");
    assert_eq!(private::alert(&"x".repeat(500)).chars().count(), 200);
}

#[test]
fn decode_on_text_shows_the_error_with_the_text() {
    assert_eq!(
        private::decode_text("hello <b>x</b>"),
        format!(
            "{HEADER}\n\n<b>error while decodeing TG File IDentifier</b> <pre><code class=\"language-FILE_ID \
             (dcdunkan/deno-tg-file-id)\">hello &lt;b&gt;x&lt;/b&gt;</code></pre>"
        )
    );
    assert!(
        private::decode_text("Mock post for a forward test. https://example.com").contains("error while decodeing")
    );
    assert!(private::decode_text("*bold* _it_ <b>x</b> hello").contains("error while decodeing"));
}

#[test]
fn decode_on_text_that_is_a_file_id_shows_it() {
    let html = private::decode_text(VOICE);
    let expected = fileid::decode_file_id(VOICE).unwrap().json(VOICE);
    assert_eq!(
        unescape(&html),
        format!(
            "{HEADER}\n\n <pre><code class=\"language-FILE_ID (dcdunkan/deno-tg-file-id)\">{expected}</code></pre>"
        )
    );
}

#[test]
fn decode_on_media_shows_both_ids() {
    let unique = "AgADBwAH";
    let html = private::decode_media(VAEGRAM_PHOTO, unique);
    let file = fileid::decode_file_id(VAEGRAM_PHOTO).unwrap().json(VAEGRAM_PHOTO);
    let unique_json = fileid::decode_file_unique_id(unique).unwrap().json(unique);
    assert_eq!(
        unescape(&html),
        format!(
            "{HEADER}\n\n <pre><code class=\"language-FILE_ID (dcdunkan/deno-tg-file-id)\">{file}</code></pre>\n\n \
             <pre><code class=\"language-FILE_UNIQUE_ID (dcdunkan/deno-tg-file-id)\">{unique_json}</code></pre>"
        )
    );
    assert!(private::decode_media(VAEGRAM_PHOTO, "!").contains("error while decodeing TG File UNIQUE IDentifier"));
    assert!(private::decode_media("x", unique).contains("error while decodeing TG File IDentifier"));
}

#[test]
fn voice_id_prints_as_the_library_readme() {
    assert_eq!(
        fileid::decode_file_id(VOICE).unwrap().json(VOICE),
        format!(
            "{{\n  \"version\": 4,\n  \"subVersion\": 30,\n  \"typeId\": 3,\n  \"dcId\": 4,\n  \"hasReference\": true,\n  \
             \"hasWebLocation\": false,\n  \"fileType\": \"voice\",\n  \"fileReference\": \
             \"010004dd26603be3db1e55adc51b7970f5af5e51915875ccdc\",\n  \"id\": \"5899747659685562555n\",\n  \
             \"access_hash\": \"4747619738920652415n\",\n  \"FILE_ID\": \"{VOICE}\"\n}}"
        )
    );
}

#[test]
fn photo_id_reads_the_thumbnail_tail() {
    assert_eq!(
        fileid::decode_file_id(PHOTO).unwrap().json(PHOTO),
        format!(
            "{{\n  \"version\": 4,\n  \"subVersion\": 30,\n  \"typeId\": 2,\n  \"dcId\": 4,\n  \"hasReference\": true,\n  \
             \"hasWebLocation\": false,\n  \"fileType\": \"photo\",\n  \"fileReference\": \
             \"010004dd22603be19fcd34ee1692850a5e0960116aa6e820ea\",\n  \"id\": \"5899865295001073385n\",\n  \
             \"access_hash\": \"2077696737712570409n\",\n  \"volumeId\": \"400094700815n\",\n  \"secret\": 0,\n  \
             \"photoSizeSource\": 1,\n  \"thumbTypeId\": 2,\n  \"thumbnailType\": \"x\",\n  \"localId\": 372534,\n  \
             \"FILE_ID\": \"{PHOTO}\"\n}}"
        )
    );
}

#[test]
fn vaegram_photo_id_decodes_as_it_is() {
    assert_eq!(
        fileid::decode_file_id(VAEGRAM_PHOTO).unwrap().json(VAEGRAM_PHOTO),
        format!(
            "{{\n  \"version\": 4,\n  \"subVersion\": 30,\n  \"typeId\": 2,\n  \"dcId\": 2,\n  \"hasReference\": true,\n  \
             \"hasWebLocation\": false,\n  \"fileType\": \"photo\",\n  \"fileReference\": \"0102030405\",\n  \
             \"id\": \"7n\",\n  \"access_hash\": \"8n\",\n  \"volumeId\": \"0n\",\n  \"secret\": 0,\n  \
             \"photoSizeSource\": 1,\n  \"thumbTypeId\": 2,\n  \"thumbnailType\": \"y\",\n  \"localId\": 0,\n  \
             \"FILE_ID\": \"{VAEGRAM_PHOTO}\"\n}}"
        )
    );
}

#[test]
fn profile_photos_read_the_dialog() {
    let small = fileid::decode_file_id(PROFILE_SMALL).unwrap();
    assert_eq!(small.file_type, Some("profile_photo"));
    let Location::Remote { photo: Some(tail), .. } = &small.location else { panic!("photo tail") };
    assert_eq!(tail.size_source, 2);
    assert_eq!(
        tail.source,
        Source::DialogPhoto {
            big: false,
            dialog_id: 129_377_043,
            dialog_access_hash: 4_387_826_778_156_403_962,
            local_id: 506_915
        }
    );
    let json = small.json(PROFILE_SMALL);
    assert!(json.contains("\"secret\": 0,\n  \"photoSizeSource\": 2,\n  \"photoSize\": \"small\",\n  \"dialogId\""));
    let big = fileid::decode_file_id(PROFILE_BIG).unwrap();
    assert!(big.json(PROFILE_BIG).contains("\"photoSize\": \"big\""));
}

#[test]
fn sticker_set_thumbnail_reads_the_set() {
    let thumb = fileid::decode_file_id(SET_THUMB).unwrap();
    assert_eq!(thumb.file_type, Some("thumbnail"));
    let Location::Remote { photo: Some(tail), .. } = &thumb.location else { panic!("photo tail") };
    assert_eq!(
        tail.source,
        Source::StickerSetThumbnail {
            set_id: 1_435_798_118_124_748_815,
            set_access_hash: 3_124_985_936_679_981_409,
            local_id: 17_982
        }
    );
}

#[test]
fn web_ids_keep_the_library_access_hash_quirk() {
    assert_eq!(
        fileid::decode_file_id(WEB).unwrap().json(WEB),
        format!(
            "{{\n  \"version\": 2,\n  \"subVersion\": 0,\n  \"typeId\": 4,\n  \"dcId\": 1,\n  \"hasReference\": false,\n  \
             \"hasWebLocation\": true,\n  \"fileType\": \"video\",\n  \"url\": \"https://example.com/a.jpg\",\n  \
             \"access_hash\": \"7308339910404498735n\",\n  \"FILE_ID\": \"{WEB}\"\n}}"
        )
    );
}

#[test]
fn unique_ids_decode_by_length() {
    let document = fileid::decode_file_unique_id("AgADuwgAAj0d4FE").unwrap();
    assert_eq!(document.location, UniqueLocation::Id(5_899_747_659_685_562_555));
    assert_eq!(
        document.json("AgADuwgAAj0d4FE"),
        "{\n  \"typeId\": 2,\n  \"type\": \"document\",\n  \"id\": \"5899747659685562555n\",\n  \
         \"FILE_UNIQUE_ID\": \"AgADuwgAAj0d4FE\"\n}"
    );
    let photo = fileid::decode_file_unique_id("AQADD6WAJ10AAzavBQAB").unwrap();
    assert_eq!(photo.location, UniqueLocation::Photo { volume_id: 400_094_700_815, local_id: 372_534 });
    assert!(photo.json("AQADD6WAJ10AAzavBQAB").contains("\"volumeId\": \"400094700815n\",\n  \"localId\": 372534"));
    assert_eq!(fileid::decode_file_unique_id("AgADBwAH").unwrap().location, UniqueLocation::Id(7));
    assert_eq!(fileid::decode_file_unique_id("BgADBwAH"), None);
    assert_eq!(fileid::decode_file_unique_id("AgAD"), None);
}

#[test]
fn broken_ids_fail() {
    for text in ["", "a", "hello", "AgACAgUAAxkBAAIBY2Zx", "abcde"] {
        assert_eq!(fileid::decode_file_id(text), None, "{text}");
    }
}

#[test]
fn dc_info_reads_like_the_original() {
    assert_eq!(
        private::dc_info(5, 1_795_711_946),
        "<b>DC ID</b>: <code>5</code>\n<b>Uploaded On</b>: <code>26 November 2026 at 16:52:26 UTC</code>"
    );
    assert_eq!(private::upload_date(978_663_845), "5 January 2001 at 03:04:05 UTC");
    assert_eq!(fileid::decode_file_id(VAEGRAM_PHOTO).unwrap().dc_id, 2);
}
