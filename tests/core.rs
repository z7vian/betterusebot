use std::collections::HashSet;
use std::sync::Arc;

use betterusebot::core::answer::Preview;
use betterusebot::core::callback::Press;
use betterusebot::core::catalog::{CATEGORIES, PROVIDERS};
use betterusebot::core::icons;
use betterusebot::core::query::{self, Ask, parse};
use betterusebot::core::screen::{Action, Style};
use betterusebot::core::settings::{Choice, categories_answer, menu, providers_answer};
use betterusebot::core::spoiler::{self, Tap};
use betterusebot::core::utilities::InlineId;
use betterusebot::{State, register, telegram};
use vaegram::Client;
use vaegram::types::InlineMessageId;

const OWNER: i64 = 5_000_000_001;

#[test]
fn every_provider_is_unique_within_an_existing_category() {
    let mut seen = HashSet::new();
    for p in PROVIDERS {
        assert!(CATEGORIES.iter().any(|c| c.id == p.category), "{} has no category", p.name);
        assert!(seen.insert((p.category, p.id)), "{} repeats {}:{}", p.name, p.category, p.id);
    }
}

#[test]
fn presses_survive_encoding() {
    for press in [
        Press::Category { category: Some(11), owner: OWNER },
        Press::Category { category: None, owner: OWNER },
        Press::Provider { category: 4, provider: 36, owner: OWNER },
    ] {
        assert_eq!(Press::decode(&press.encode()), Some(press));
    }
    assert_eq!(Press::Category { category: None, owner: 7 }.encode(), "jms:0:7");
    assert_eq!(Press::Provider { category: 11, provider: 43, owner: 7 }.encode(), "jmf:43:11:7");
}

#[test]
fn junk_callback_data_is_rejected() {
    for data in ["", "jms", "jms:1", "jms:x:1", "jmf:1:2", "jmf:1:2:3:4", "other:1:2", "jms:300:1"] {
        assert_eq!(Press::decode(data), None, "{data:?}");
    }
}

#[test]
fn inline_queries_pick_the_category_and_provider_they_name() {
    assert_eq!(parse(""), Ask::Categories);
    assert_eq!(parse("   "), Ask::Categories);
    assert_eq!(parse("4"), Ask::Providers(4));
    assert_eq!(parse("4 4 Hold that door!"), Ask::Named { category: 4, provider: 4, text: "Hold that door!" });
    assert_eq!(parse("11 43 Durov"), Ask::Named { category: 11, provider: 43, text: "Durov" });
    assert_eq!(parse("6 81"), Ask::Named { category: 6, provider: 81, text: "" });
}

#[test]
fn inline_queries_without_a_known_pair_use_the_default_provider() {
    assert_eq!(parse("hello"), Ask::Default("hello"));
    assert_eq!(parse("99 bottles"), Ask::Default("99 bottles"));
    assert_eq!(parse("4 999 x"), Ask::Default("4 999 x"));
    assert_eq!(parse("2+2*3"), Ask::Default("2+2*3"));
    assert_eq!(parse("100 usd to eur"), Ask::Default("100 usd to eur"));
}

fn labels(rows: &[Vec<betterusebot::core::screen::Button>]) -> Vec<Vec<&str>> {
    rows.iter().map(|r| r.iter().map(|b| b.text.as_str()).collect()).collect()
}

#[test]
fn category_list_marks_the_chosen_category() {
    let screen = menu(Some(Choice { category: 4, provider: 36 }), None, OWNER);
    assert_eq!(
        labels(&screen.rows),
        [
            vec!["Comics", "Videos", "Books"],
            vec!["👉 Telegram", "Memes", "Search Engines"],
            vec!["AI", "Transliteration", "Telegram Formatting"],
            vec!["Dev", "GiFs"],
            vec!["🔍", "🌐"],
        ]
    );
    assert_eq!(screen.rows[1][0].action, Action::Callback(format!("jms:4:{OWNER}")));
}

#[test]
fn provider_list_marks_the_chosen_provider_and_goes_back() {
    let screen = menu(Some(Choice { category: 4, provider: 36 }), Some(4), OWNER);
    assert_eq!(
        labels(&screen.rows),
        [
            vec!["No SPOILERs Bot", "tg BOT API"],
            vec!["tg MtProto API", "✅ Utilities"],
            vec!["TG Contacts"],
            vec!["🔙 Go Back"],
            vec!["🔍", "🌐"],
        ]
    );
    assert_eq!(screen.rows[3][0].action, Action::Callback(format!("jms:0:{OWNER}")));
    assert!(screen.text.contains("\n<b><u>Utilities</u></b>: <i>"));
    assert!(screen.rows[0].iter().all(|b| b.style == Style::Success));
    assert_eq!(screen.rows[3][0].style, Style::Plain);
}

#[test]
fn a_choice_in_another_category_marks_no_provider() {
    let screen = menu(Some(Choice { category: 9, provider: 4 }), Some(4), OWNER);
    assert!(screen.rows.iter().flatten().all(|b| !b.text.starts_with('✅')));
}

#[test]
fn callback_data_fits_telegrams_64_bytes() {
    for open in [None, Some(2), Some(9), Some(11)] {
        for b in menu(None, open, i64::MIN).rows.iter().flatten() {
            if let Action::Callback(data) = &b.action {
                assert!(data.len() <= 64, "{data}");
            }
        }
    }
}

#[test]
fn provider_names_are_escaped_in_the_menu_text() {
    let screen = menu(None, Some(2), OWNER);
    assert!(screen.text.contains("Google Play Movies &amp; TV"));
}

#[test]
fn the_empty_query_lists_categories_and_marks_the_chosen_one() {
    let answer = categories_answer(Some(Choice { category: 4, provider: 36 }), OWNER);
    let titles: Vec<_> = answer.results.iter().map(|r| (r.id.as_str(), r.title.as_str())).collect();
    assert_eq!(titles.len(), CATEGORIES.len());
    assert_eq!(titles[0], ("SM 1 ", " Comics"));
    assert_eq!(titles[3], ("SM 4 ", "👉  Telegram"));
    assert_eq!(answer.results[3].description.as_deref(), Some("Type 4 <your query> (do not click here)"));
    assert_eq!(answer.button.as_deref(), Some("enter 'something' to Get Started"));
    assert_eq!(answer.results[3].thumb.as_deref(), Some(icons::CATEGORY_TELEGRAM));
    assert_eq!(answer.results[8].thumb.as_deref(), Some(icons::CATEGORY_TELEGRAM));
    let screen = menu(None, None, OWNER);
    assert_eq!(screen.preview, Preview::Image(icons::SETTINGS.to_owned()));
}

#[test]
fn a_category_number_lists_its_providers_and_marks_the_chosen_one() {
    let answer = providers_answer(Some(Choice { category: 4, provider: 36 }), 4, OWNER);
    let titles: Vec<_> = answer.results.iter().map(|r| (r.id.as_str(), r.title.as_str())).collect();
    assert_eq!(titles[0], ("SJ 4 4 ", "👉  Telegram  No SPOILERs Bot"));
    assert_eq!(titles[3], ("SJ 4 36 ", "👉  Telegram ✅  Utilities"));
    assert_eq!(answer.results[3].description.as_deref(), Some("Type 4 36 <your query> (do not click here)"));
    assert_eq!(answer.button.as_deref(), Some("Telegram:  Enter Query"));
    assert_eq!(answer.results[3].thumb.as_deref(), Some(icons::LMGTFY));

    let other = providers_answer(None, 2, OWNER);
    assert_eq!(other.results[0].title, " Videos  NetFlix");
}

#[test]
fn providers_get_the_query_without_the_numbers_that_pick_them() {
    assert_eq!(query::text("4 4 Hold that door!"), "Hold that door!");
    assert_eq!(query::text("  hello world "), "hello world");
    assert_eq!(query::text("4"), "");
}

#[test]
fn spoiler_placeholders_carry_the_first_ten_characters() {
    let answer = spoiler::answer("secret text that is long");
    assert_eq!(answer.results.len(), 1);
    assert_eq!(answer.results[0].id, "spoilme^secret tex");
    assert!(spoiler::answer("").results.is_empty());
}

#[test]
fn spoiler_buttons_and_links_round_trip() {
    assert_eq!(spoiler::tap("spoilme^289"), Some(Tap::Reveal(289)));
    assert_eq!(spoiler::tap("spoilme^wait"), Some(Tap::Pending));
    assert_eq!(spoiler::tap("spoilme^hello"), None);
    let placeholder = &spoiler::answer("12345").results[0];
    assert_eq!(placeholder.id, "spoilme^12345");
    let Action::Callback(data) = &placeholder.rows[0][0].action else { panic!("callback expected") };
    assert_eq!(spoiler::tap(data), Some(Tap::Pending));
    assert_eq!(spoiler::tap("jms:0:1"), None);
    assert_eq!(spoiler::reveal_url("examplebot", 289), "https://t.me/examplebot?start=spoilme_289");
    assert_eq!(spoiler::start_id("spoilme_289"), Some(289));
    assert_eq!(spoiler::start_id("spoilme_x"), None);
    assert_eq!(spoiler::start_id("inline"), None);
}

#[test]
fn a_spoiler_post_for_forwarding_carries_a_link_button() {
    let (post, rows) = spoiler::shared(OWNER, "Ann", None, 289, "examplebot");
    assert!(post.html.contains("sent a Spoiler!"));
    assert!(post.html.contains(&OWNER.to_string()));
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].len(), 1);
    assert_eq!(rows[0][0].text, "Tap to reveal");
    assert_eq!(rows[0][0].action, Action::Url("https://t.me/examplebot?start=spoilme_289".to_owned()));
}

#[test]
fn a_message_becomes_a_spoiler_only_when_it_has_text_or_a_file() {
    assert_eq!(spoiler::Stored::message("  ", None), None);
    assert_eq!(
        spoiler::Stored::message(" <b>hi</b> ", None),
        Some(spoiler::Stored { text: "<b>hi</b>".to_owned(), html: true, file_id: None })
    );
    let bare = spoiler::Stored::message("", Some("file")).unwrap();
    assert_eq!((bare.text.as_str(), bare.html, bare.file_id.as_deref()), ("", true, Some("file")));
    let plain = spoiler::Stored::plain("<b>not html</b>");
    assert_eq!((plain.text.as_str(), plain.html, plain.file_id), ("<b>not html</b>", false, None));
}

#[test]
fn inline_message_ids_decode_to_their_parts() {
    let id: InlineMessageId = "AgAAABXNWwcAAAAAKgAAAE-XIcX_____".parse().unwrap();
    let parts = telegram::inline_id(&id).unwrap();
    assert_eq!(parts, InlineId::Long { dc_id: 2, owner_id: 123_456_789, id: 42, access_hash: -987_654_321 });
    assert_eq!(parts.words(), [2, 123_456_789, 0, 42, -987_654_321]);
    let short = telegram::decode_inline_id("BAAAAPv_________BwAAAAAAAAA").unwrap();
    assert_eq!(short, InlineId::Short { dc_id: 4, id: -5, access_hash: 7 });
    assert_eq!(short.words(), [4, -5, -1, 7, 0]);
    assert!(telegram::decode_inline_id("not base64!").is_none());
}

#[test]
fn handlers_register_without_a_connection() {
    let _ = register as fn(&Client, Arc<State>);
}
