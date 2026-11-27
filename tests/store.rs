use betterusebot::core::settings::Choice;
use betterusebot::core::spoiler::Stored;
use betterusebot::store::Store;

#[test]
fn a_user_without_a_choice_has_none_until_they_pick_one() {
    let store = Store::in_memory().unwrap();
    assert_eq!(store.choice(1).unwrap(), None);
    store.set_choice(1, Choice { category: 6, provider: 81 }).unwrap();
    store.set_choice(1, Choice { category: 4, provider: 36 }).unwrap();
    assert_eq!(store.choice(1).unwrap(), Some(Choice { category: 4, provider: 36 }));
    assert_eq!(store.choice(2).unwrap(), None);
}

#[test]
fn spoilers_get_increasing_ids_and_keep_their_text() {
    let store = Store::in_memory().unwrap();
    let first = store.add_spoiler(1, &Stored::plain("Hold that door!"), 1_700_000_000).unwrap();
    let second = store.add_spoiler(2, &Stored::plain("<b>not html</b> 👀"), 1_700_000_001).unwrap();
    assert!(second > first);
    assert_eq!(store.spoiler(first).unwrap(), Some(Stored::plain("Hold that door!")));
    assert_eq!(store.spoiler(second).unwrap(), Some(Stored::plain("<b>not html</b> 👀")));
    assert_eq!(store.spoiler(second + 1).unwrap(), None);
}

#[test]
fn message_spoilers_keep_their_formatting_and_file() {
    let store = Store::in_memory().unwrap();
    let text = Stored::message("<b>bold</b> and <a href=\"https://example.com\">a link</a>", None).unwrap();
    let photo = Stored::message("the caption", Some("AgACAgIAAxkBAAIBQ")).unwrap();
    let bare = Stored::message("", Some("BQACAgIAAxkBAAIBR")).unwrap();
    let ids: Vec<i64> =
        [&text, &photo, &bare].iter().map(|s| store.add_spoiler(7, s, 1_700_000_000).unwrap()).collect();
    assert_eq!(store.spoiler(ids[0]).unwrap().as_ref(), Some(&text));
    assert_eq!(store.spoiler(ids[1]).unwrap().as_ref(), Some(&photo));
    assert_eq!(store.spoiler(ids[2]).unwrap().as_ref(), Some(&bare));
}

#[test]
fn a_database_from_before_media_spoilers_keeps_its_rows_as_plain_text() {
    let path = std::env::temp_dir().join(format!("betterusebot-spoilers-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    {
        let old = rusqlite::Connection::open(&path).unwrap();
        old.execute_batch(
            "CREATE TABLE spoilers (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 owner_id INTEGER NOT NULL,
                 text TEXT NOT NULL,
                 created_at INTEGER NOT NULL
             );
             INSERT INTO spoilers (owner_id, text, created_at) VALUES (1, 'old <spoiler>', 1700000000);",
        )
        .unwrap();
    }
    let store = Store::open(&path).unwrap();
    assert_eq!(store.spoiler(1).unwrap(), Some(Stored::plain("old <spoiler>")));
    let id = store.add_spoiler(1, &Stored::message("new", Some("AgACAgIAAxkBAAIBQ")).unwrap(), 1_700_000_001).unwrap();
    assert_eq!(store.spoiler(id).unwrap().unwrap().file_id.as_deref(), Some("AgACAgIAAxkBAAIBQ"));
    drop(store);
    Store::open(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn generation_requests_stop_at_the_daily_limit_and_start_again_the_next_day() {
    let store = Store::in_memory().unwrap();
    assert!(store.spend_generation(1, 100, 2).unwrap());
    assert!(store.spend_generation(1, 100, 2).unwrap());
    assert!(!store.spend_generation(1, 100, 2).unwrap());
    assert!(!store.spend_generation(1, 100, 2).unwrap());
    assert!(store.spend_generation(2, 100, 2).unwrap());
    assert!(store.spend_generation(1, 100, 3).unwrap());
    assert!(store.spend_generation(1, 101, 2).unwrap());
    assert!(!store.spend_generation(3, 101, 0).unwrap());
}
