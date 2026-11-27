use betterusebot::core::settings::Choice;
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
    let first = store.add_spoiler(1, "Hold that door!", 1_700_000_000).unwrap();
    let second = store.add_spoiler(2, "<b>not html</b> 👀", 1_700_000_001).unwrap();
    assert!(second > first);
    assert_eq!(store.spoiler(first).unwrap().as_deref(), Some("Hold that door!"));
    assert_eq!(store.spoiler(second).unwrap().as_deref(), Some("<b>not html</b> 👀"));
    assert_eq!(store.spoiler(second + 1).unwrap(), None);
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
