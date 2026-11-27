use std::collections::HashSet;

use betterusebot::core::callback::Press;
use betterusebot::core::catalog::{CATEGORIES, PROVIDERS};
use betterusebot::core::query::{Ask, parse};
use betterusebot::core::screen::Action;
use betterusebot::core::settings::{Choice, menu};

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
    assert!(screen.text.contains("\nUtilities: "));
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
