use std::collections::BTreeMap;

use clipekho_core::formats::{FORMATS, find};
use clipekho_core::history::{Captured, History, Query};
use clipekho_core::settings::{Action, Settings};
use clipekho_core::{Key, Payload};
use tempfile::TempDir;

fn on(action: Action) -> BTreeMap<String, Action> {
    FORMATS.iter().map(|f| (f.id.to_string(), action)).collect()
}
fn x(n: usize) -> String {
    "a1b2c3d4e5".chars().cycle().take(n).collect()
}

#[test]
fn each_format_is_found_when_it_is_on() {
    let samples = [
        ("auth_header", "Authorization: Bearer abc123def456".to_string()),
        (
            "auth_header",
            "curl -H 'authorization: Basic dXNlcjpwYXNz' https://api.example.com".into(),
        ),
        ("auth_header", r#"{"Authorization": "Token 9f8e7d6c5b4a"}"#.into()),
        ("bearer", format!("Bearer {}", x(32))),
        ("api_header", "x-api-key: 9f8e7d6c5b4a".into()),
        ("cookie", "Cookie: session=9f8e7d6c5b4a; theme=dark".into()),
        ("link_password", "postgres://admin:s3cretpw@db.internal:5432/app".into()),
        ("connection", "Server=db;User Id=sa;Password=s3cretpw;".into()),
        ("curl_user", "curl -u admin:s3cretpw https://example.com".into()),
        ("assignment", "DB_PASSWORD=s3cretpw99".into()),
        ("gitlab", format!("glpat-{}", x(20))),
        ("package", format!("npm_{}", x(36))),
        ("cloud", format!("dop_v1_{}", x(64))),
        ("messaging", format!("https://hooks.slack.com/services/{}", x(44))),
        ("work_tools", format!("lin_api_{}", x(40))),
        ("key_files", format!("A3-{}", "ABC123-ABCDEF-GHIJK-LMNOP-QRSTU-VWXYZ")),
    ];
    for (id, text) in samples {
        let one = BTreeMap::from([(id.to_string(), Action::Mask)]);
        assert!(find(&text, &one).is_some(), "{id}: {text}");
    }
}

#[test]
fn placeholders_and_ordinary_text_match_nothing() {
    let all = on(Action::Mask);
    for text in [
        "Authorization: Bearer <token>",
        "Authorization: Bearer $TOKEN",
        "Authorization: Bearer {{token}}",
        "Bearer authentication is described in RFC 6750",
        "the api key: ask your admin",
        "https://example.com:8080/a@b",
        "git@github.com:owner/repo.git",
        "postgres://user:<password>@host/db",
        "password=${DB_PASSWORD};",
        "Set the cookie: it expires tomorrow",
    ] {
        assert_eq!(find(text, &all), None, "{text}");
    }
}

#[test]
fn nothing_is_on_until_you_choose_it_and_dont_save_wins() {
    let text = "Authorization: Bearer abc123def456";
    assert!(Settings::default().formats.is_empty());
    assert_eq!(find(text, &BTreeMap::new()), None);
    let mut both = BTreeMap::from([("auth_header".to_string(), Action::Mask)]);
    assert_eq!(find(text, &both).unwrap().0, Action::Mask);
    both.insert("assignment".into(), Action::Skip);
    assert_eq!(
        find("Authorization: Bearer abc123def456\npassword=s3cretpw99", &both)
            .unwrap()
            .0,
        Action::Skip
    );
}

#[test]
fn a_chosen_format_is_masked_or_not_saved() {
    let dir = TempDir::new().unwrap();
    let mut h = History::open(&dir.path().join("t.db"), &Key::from([7; 32])).unwrap();
    let cap = || Captured {
        payload: Payload {
            text: Some("Authorization: Bearer abc123def456".into()),
            ..Default::default()
        },
        ..Default::default()
    };
    let choose = |h: &mut History, a| {
        h.set_settings(
            Settings {
                formats: BTreeMap::from([("auth_header".to_string(), a)]),
                ..Default::default()
            },
            0,
        )
        .unwrap()
    };
    choose(&mut h, Action::Skip);
    assert_eq!(h.add(cap(), 1).unwrap(), None);
    choose(&mut h, Action::Mask);
    h.add(cap(), 2).unwrap().unwrap();
    let m = h.query(&Query::default())[0].clone();
    assert_eq!(
        (m.secret.as_deref(), m.text.as_str()),
        (Some("Authorization header"), "Authorization: Bearer ••••••••")
    );
}

const HEADER: &str = "Authorization: Bearer abc123def456";
const NOW: i64 = 1_800_000_000_000;

fn saved(at: i64) -> (TempDir, History) {
    let dir = TempDir::new().unwrap();
    let mut h = History::open(&dir.path().join("t.db"), &Key::from([7; 32])).unwrap();
    for (i, text) in [HEADER, "ordinary words"].into_iter().enumerate() {
        h.add(
            Captured {
                payload: Payload {
                    text: Some(text.into()),
                    ..Default::default()
                },
                ..Default::default()
            },
            at + i as i64,
        )
        .unwrap();
    }
    (dir, h)
}
fn with(a: Action) -> Settings {
    Settings {
        formats: BTreeMap::from([("auth_header".to_string(), a)]),
        keep: None,
        ..Default::default()
    }
}
fn shown(h: &History) -> Vec<(String, Option<String>)> {
    h.query(&Query::default())
        .iter()
        .map(|m| (m.text.clone(), m.secret.clone()))
        .collect()
}

#[test]
fn a_changed_format_applies_to_clips_already_saved() {
    let (dir, mut h) = saved(NOW);
    h.set_settings(with(Action::Mask), NOW + 10).unwrap();
    assert_eq!(
        shown(&h),
        [
            ("ordinary words".into(), None),
            (
                "Authorization: Bearer ••••••••".into(),
                Some("Authorization header".into())
            )
        ]
    );
    drop(h);
    let mut h = History::open(&dir.path().join("t.db"), &Key::from([7; 32])).unwrap();
    assert_eq!(
        shown(&h)[1].1.as_deref(),
        Some("Authorization header"),
        "kept after a restart"
    );
    h.set_settings(with(Action::Off), NOW + 20).unwrap();
    assert_eq!(shown(&h)[1], (HEADER.into(), None));
}

#[test]
fn dont_save_deletes_saved_matches_and_says_so_first() {
    let (_dir, mut h) = saved(NOW);
    assert_eq!(h.would_trim(&with(Action::Skip), NOW + 10), 1);
    assert_eq!(h.would_trim(&with(Action::Mask), NOW + 10), 0);
    h.set_settings(with(Action::Skip), NOW + 10).unwrap();
    assert_eq!(shown(&h), [("ordinary words".into(), None)]);
}

#[test]
fn masking_an_old_clip_counts_from_when_it_was_masked() {
    let (dir, mut h) = saved(NOW);
    let later = NOW + 60 * 60_000;
    assert_eq!(h.would_trim(&with(Action::Mask), later), 0);
    assert_eq!(h.set_settings(with(Action::Mask), later).unwrap(), 0);
    assert_eq!(shown(&h).len(), 2);
    drop(h);
    let mut h = History::open(&dir.path().join("t.db"), &Key::from([7; 32])).unwrap();
    // Another privacy change does not start the time again
    let mut more = with(Action::Mask);
    more.formats.insert("cookie".into(), Action::Mask);
    h.set_settings(more, later + 5 * 60_000).unwrap();
    assert_eq!(h.expire(later + 9 * 60_000).unwrap(), 0);
    assert_eq!(h.expire(later + 10 * 60_000).unwrap(), 1);
    assert_eq!(shown(&h), [("ordinary words".into(), None)]);
}

/// The same file the Privacy page shows: [before, secret in pieces, after]
type Example = (String, Vec<String>, String);
fn examples() -> BTreeMap<String, Vec<Example>> {
    serde_json::from_str(include_str!("../../../src/examples.json")).unwrap()
}
fn whole((before, secret, after): &Example) -> String {
    format!("{before}{}{after}", secret.concat())
}

#[test]
fn every_example_on_the_privacy_page_is_really_detected() {
    let examples = examples();
    for f in FORMATS {
        for e in &examples[f.id] {
            let only = BTreeMap::from([(f.id.to_string(), Action::Mask)]);
            assert!(find(&whole(e), &only).is_some(), "{}: {}", f.id, whole(e));
        }
    }
    for e in ["private_key", "api_key", "card"].iter().flat_map(|id| &examples[*id]) {
        assert!(
            clipekho_core::classify::classify(&whole(e)).secret.is_some(),
            "{}",
            whole(e)
        );
    }
    assert_eq!(examples.len(), FORMATS.len() + 3);
}

const AWS: &str = "AWS_ACCESS_KEY_ID=AKIAIOSFODNN7EXAMPLE";

fn choosing(id: &str, a: Action) -> Settings {
    Settings {
        formats: BTreeMap::from([(id.to_string(), a)]),
        keep: None,
        ..Default::default()
    }
}
fn copy(h: &mut History, text: &str, at: i64) -> Option<i64> {
    h.add(
        Captured {
            payload: Payload {
                text: Some(text.into()),
                ..Default::default()
            },
            ..Default::default()
        },
        at,
    )
    .unwrap()
}

#[test]
fn keys_and_cards_are_masked_until_you_choose_otherwise() {
    let (_dir, mut h) = saved(NOW);
    copy(&mut h, AWS, NOW + 5);
    assert_eq!(
        shown(&h)[0],
        ("AWS_ACCESS_KEY_ID=••••••••".into(), Some("AWS access key".into()))
    );
    h.set_settings(choosing("api_key", Action::Off), NOW + 10).unwrap();
    assert_eq!(shown(&h)[0], (AWS.into(), None));
    assert_eq!(h.would_trim(&choosing("api_key", Action::Skip), NOW + 20), 1);
    h.set_settings(choosing("api_key", Action::Skip), NOW + 20).unwrap();
    assert_eq!(shown(&h).len(), 2);
    assert_eq!(copy(&mut h, AWS, NOW + 30), None);
}

#[test]
fn turning_cards_off_keeps_keys_masked() {
    let off = BTreeMap::from([("card".to_string(), Action::Off)]);
    assert_eq!(find("4242 4242 4242 4242", &off), None);
    assert_eq!(
        find(&format!("{AWS} 4242 4242 4242 4242"), &off),
        Some((Action::Mask, "AWS access key"))
    );
}

#[test]
fn a_1password_clip_stays_masked_whatever_you_turn_off() {
    let (_dir, mut h) = saved(NOW);
    h.add(
        Captured {
            payload: Payload {
                text: Some(AWS.into()),
                ..Default::default()
            },
            app_id: Some("com.1password.1password".into()),
            ..Default::default()
        },
        NOW + 5,
    )
    .unwrap();
    h.set_settings(choosing("api_key", Action::Off), NOW + 10).unwrap();
    assert_eq!(shown(&h)[0], (String::new(), Some("1Password".into())));
}

#[test]
fn every_example_shows_its_surroundings_but_never_its_secret() {
    for (id, all) in examples() {
        for e in &all {
            let shown = clipekho_core::redact::masked(&whole(e));
            for part in e.1.iter().filter(|p| p.chars().count() > 3) {
                assert!(!shown.contains(part.as_str()), "{id}: {shown}");
            }
        }
    }
}
