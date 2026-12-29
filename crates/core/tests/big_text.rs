//! A huge copy must never freeze the app, so only its start is searched for secrets.
use std::collections::BTreeMap;

use clipekho_core::history::{Captured, History, Query};
use clipekho_core::{Key, Payload, SCAN, formats};

const SECRET: &str = " AKIAIOSFODNN7EXAMPLE ";

fn long(n: usize) -> String {
    "żółw line of a log file\n".repeat(n / 27 + 1)
}

#[test]
fn a_secret_is_found_in_the_searched_part_only() {
    assert!(formats::find(&(SECRET.to_string() + &long(SCAN)), &BTreeMap::new()).is_some());
    assert!(formats::find(&(long(SCAN) + SECRET), &BTreeMap::new()).is_none());
}

#[test]
fn a_huge_text_is_saved_but_never_pasted_safely_half_checked() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = History::open(&dir.path().join("t.db"), &Key::from([7; 32])).unwrap();
    let mut add = |text: String, at| {
        h.add(
            Captured {
                payload: Payload {
                    text: Some(text),
                    ..Default::default()
                },
                ..Default::default()
            },
            at,
        )
        .unwrap()
        .unwrap()
    };
    let (big, small) = (add(long(SCAN) + SECRET, 1), add(SECRET.into(), 2));
    assert_eq!(h.query(&Query::default()).len(), 2);
    assert!(
        h.preview_text(big).unwrap().len() < 20_000,
        "from memory, not the whole clip"
    );
    assert!(
        h.preview_text(small).unwrap().contains("AKIA"),
        "a hidden one is still shown on request"
    );
    assert!(h.safe_source(big).is_err());
    assert_eq!(h.safe_source(small).unwrap().redact().1, 1);
}

#[test]
fn lines_are_counted_for_the_preview() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = History::open(&dir.path().join("t.db"), &Key::from([7; 32])).unwrap();
    for (at, (text, lines)) in [("one", 1), ("one\n", 1), ("one\n\nthree", 3)].into_iter().enumerate() {
        h.add(
            Captured {
                payload: Payload {
                    text: Some(text.into()),
                    ..Default::default()
                },
                ..Default::default()
            },
            at as i64,
        )
        .unwrap();
        assert_eq!(h.newest().unwrap().lines, lines, "{text:?}");
    }
}
