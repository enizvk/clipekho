use clipekho_core::history::{Captured, History, Query};
use clipekho_core::{Key, Payload};
use tempfile::TempDir;

fn with(texts: &[&str]) -> (TempDir, History) {
    let dir = TempDir::new().unwrap();
    let mut h = History::open(&dir.path().join("t.db"), &Key::from([7; 32])).unwrap();
    for (i, t) in texts.iter().enumerate() {
        h.add(
            Captured {
                payload: Payload {
                    text: Some((*t).into()),
                    ..Default::default()
                },
                ..Default::default()
            },
            1_800_000_000_000 + i as i64,
        )
        .unwrap();
    }
    (dir, h)
}
fn search(h: &History, text: &str) -> Vec<String> {
    h.query(&Query {
        text: text.into(),
        ..Default::default()
    })
    .iter()
    .map(|m| m.text.clone())
    .collect()
}

#[test]
fn a_typo_still_finds_the_clip() {
    let (_d, h) = with(&["Send the invoice to Dana", "git log --oneline", "Lunch on Friday"]);
    for typed in [
        "invocie",
        "invoce",
        "invoicce",
        "imvoice",
        "invoi",
        "INVOCIE dana",
        "invocie dnaa",
    ] {
        assert_eq!(search(&h, typed), ["Send the invoice to Dana"], "{typed}");
    }
    assert_eq!(search(&h, "firday"), ["Lunch on Friday"]);
}

#[test]
fn exact_matches_come_before_close_ones() {
    let (_d, h) = with(&["the house", "the horse", "a mouse"]);
    assert_eq!(search(&h, "house")[0], "the house");
    assert!(search(&h, "house").contains(&"the horse".to_string()));
}

#[test]
fn short_words_and_numbers_must_match_exactly() {
    let (_d, h) = with(&["cat", "order 48213", "something else"]);
    for typed in ["cot", "48214", "zebra"] {
        assert!(search(&h, typed).is_empty(), "{typed}");
    }
}

#[test]
fn typo_search_can_be_turned_off() {
    let (_d, mut h) = with(&["Send the invoice to Dana"]);
    let s = h.settings().clone();
    assert!(s.fuzzy, "on by default");
    h.set_settings(
        clipekho_core::settings::Settings { fuzzy: false, ..s },
        1_800_000_000_001,
    )
    .unwrap();
    assert!(search(&h, "invocie").is_empty());
    assert_eq!(search(&h, "invoi").len(), 1);
}

#[test]
fn an_image_match_shows_the_words_around_it() {
    let text = "one two three four five Total due\nFriday. Invoice number 1042";
    let hit = |q: &str, fuzzy| clipekho_core::fuzzy::hit(text, q, fuzzy).map(|h| h.join("|"));
    assert_eq!(
        hit("INVOICE", true).as_deref(),
        Some("…five Total due Friday. |Invoice| number 1042")
    );
    assert_eq!(hit("invocie", true), hit("invoice", true));
    assert_eq!((hit("invocie", false), hit("zebra", true)), (None, None));
}
