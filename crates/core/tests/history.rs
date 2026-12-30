use clipekho_core::history::{Captured, Clear, History, Query, UNDO_MS};
use clipekho_core::settings::{OpenAt, Period, Secrets, Settings, Unit, Updates};
use clipekho_core::{Error, Key, Kind, Payload};
use tempfile::TempDir;

const MIN: i64 = 60_000;
const HOUR: i64 = 60 * MIN;
const DAY: i64 = 24 * HOUR;
const NOW: i64 = 1_800_000_000_000;

struct Box1 {
    dir: TempDir,
    h: History,
}
fn new() -> Box1 {
    let dir = TempDir::new().unwrap();
    let h = History::open(&dir.path().join("t.db"), &Key::from([7; 32])).unwrap();
    Box1 { dir, h }
}
fn cap(s: &str) -> Captured {
    Captured {
        payload: Payload {
            text: Some(s.into()),
            ..Default::default()
        },
        app: Some("Notes".into()),
        app_id: Some("com.notes".into()),
        source: None,
        formats: vec![],
    }
}
fn texts(h: &History, q: &str) -> Vec<String> {
    h.query(&Query {
        text: q.into(),
        ..Default::default()
    })
    .into_iter()
    .map(|c| c.text.clone())
    .collect()
}
fn reopen(b: Box1) -> Box1 {
    let Box1 { dir, h } = b;
    drop(h);
    let h = History::open(&dir.path().join("t.db"), &Key::from([7; 32])).unwrap();
    Box1 { dir, h }
}

#[test]
fn newest_clip_comes_first_and_survives_a_restart() {
    let mut b = new();
    b.h.add(cap("one"), NOW).unwrap();
    b.h.add(cap("two"), NOW + 1).unwrap();
    let b = reopen(b);
    assert_eq!(texts(&b.h, ""), ["two", "one"]);
    let id = b.h.query(&Query::default())[0].id;
    assert_eq!(b.h.payload(id).unwrap().text.as_deref(), Some("two"));
}

#[test]
fn copying_the_same_text_again_moves_it_up() {
    let mut b = new();
    let id = b.h.add(cap("one"), NOW).unwrap().unwrap();
    b.h.add(cap("two"), NOW + 1).unwrap();
    b.h.toggle_pin(id).unwrap();
    assert_eq!(b.h.add(cap("one"), NOW + 2).unwrap(), Some(id));
    let all = b.h.query(&Query::default());
    assert_eq!(all.len(), 2);
    assert!(all.iter().any(|c| c.id == id && c.pinned), "keeps the pin");
}

#[test]
fn nothing_readable_reaches_the_disk() {
    let mut b = new();
    let mut c = cap("needle-in-haystack");
    c.app = Some("UniqueAppName".into());
    b.h.add(c, NOW).unwrap();
    b.h.add_list("SecretListName", "#112233").unwrap();
    drop(b.h);
    for f in std::fs::read_dir(b.dir.path()).unwrap() {
        let bytes = std::fs::read(f.unwrap().path()).unwrap();
        let s = String::from_utf8_lossy(&bytes);
        for w in ["needle", "UniqueAppName", "SecretListName"] {
            assert!(!s.contains(w), "{w} is on disk");
        }
    }
}

#[test]
fn a_wrong_key_is_an_error_and_keeps_the_data() {
    let mut b = new();
    b.h.add(cap("one"), NOW).unwrap();
    let path = b.dir.path().join("t.db");
    drop(b.h);
    assert!(matches!(
        History::open(&path, &Key::from([8; 32])),
        Err(Error::WrongKey)
    ));
    let h = History::open(&path, &Key::from([7; 32])).unwrap();
    assert_eq!(texts(&h, ""), ["one"]);
}

#[test]
fn a_record_moved_to_another_id_does_not_open() {
    let mut b = new();
    b.h.add(cap("one"), NOW).unwrap();
    b.h.add(cap("two"), NOW + 1).unwrap();
    let path = b.dir.path().join("t.db");
    drop(b.h);
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute(
        "UPDATE clips SET meta = (SELECT meta FROM clips WHERE id = 1) WHERE id = 2",
        [],
    )
    .unwrap();
    drop(db);
    let h = History::open(&path, &Key::from([7; 32])).unwrap();
    assert_eq!(texts(&h, ""), ["one"], "the swapped record is dropped");
    assert_eq!(h.damaged(), 1);
}

#[test]
fn search_needs_every_word_in_text_or_app() {
    let mut b = new();
    b.h.add(cap("Launch checklist"), NOW).unwrap();
    b.h.add(cap("Dinner menu"), NOW + 1).unwrap();
    assert_eq!(texts(&b.h, "LAUNCH notes"), ["Launch checklist"]);
    assert_eq!(texts(&b.h, "launch menu"), Vec::<String>::new());
}

#[test]
fn a_secret_is_found_by_type_but_never_by_value() {
    let mut b = new();
    let id = b.h.add(cap("AKIAIOSFODNN7EXAMPLE"), NOW).unwrap().unwrap();
    assert_eq!(texts(&b.h, "akia").len(), 0);
    let hit = b.h.query(&Query {
        text: "aws".into(),
        ..Default::default()
    });
    assert_eq!(hit[0].secret.as_deref(), Some("AWS access key"));
    assert!(!hit[0].text.contains("AKIA"), "the value never leaves with the list");
    assert_eq!(b.h.payload(id).unwrap().text.as_deref(), Some("AKIAIOSFODNN7EXAMPLE"));
}

#[test]
fn secrets_expire_even_when_pinned_and_pasting_does_not_extend_them() {
    let mut b = new();
    let id = b.h.add(cap("AKIAIOSFODNN7EXAMPLE"), NOW).unwrap().unwrap();
    b.h.toggle_pin(id).unwrap();
    b.h.touch(id, NOW + 9 * MIN).unwrap();
    assert_eq!(b.h.expire(NOW + 9 * MIN).unwrap(), 0);
    assert_eq!(b.h.expire(NOW + 10 * MIN).unwrap(), 1);
    assert_eq!(reopen(b).h.query(&Query::default()).len(), 0);
}

#[test]
fn secrets_can_be_kept_out_completely() {
    let mut b = new();
    b.h.set_settings(
        Settings {
            secrets: Secrets::Never,
            ..Default::default()
        },
        NOW,
    )
    .unwrap();
    assert_eq!(b.h.add(cap("AKIAIOSFODNN7EXAMPLE"), NOW).unwrap(), None);
}

#[test]
fn a_paste_counts_as_use() {
    let mut b = new();
    let one = b.h.add(cap("one"), NOW).unwrap().unwrap();
    b.h.add(cap("two"), NOW + 1).unwrap();
    b.h.touch(one, NOW + 2).unwrap();
    assert_eq!(texts(&b.h, ""), ["one", "two"]);
}

#[test]
fn old_clips_expire_but_pinned_and_listed_ones_stay() {
    let mut b = new();
    let list = b.h.add_list("Work", "#f2b134").unwrap();
    b.h.add(cap("old"), NOW - 91 * DAY).unwrap();
    let p = b.h.add(cap("pinned"), NOW - 91 * DAY).unwrap().unwrap();
    let l = b.h.add(cap("listed"), NOW - 91 * DAY).unwrap().unwrap();
    b.h.toggle_pin(p).unwrap();
    b.h.set_list(l, Some(list)).unwrap();
    assert_eq!(b.h.expire(NOW).unwrap(), 1);
    let mut left = texts(&b.h, "");
    left.sort();
    assert_eq!(left, ["listed", "pinned"]);
}

#[test]
fn the_oldest_clips_go_first_when_over_the_limit() {
    let mut b = new();
    b.h.set_settings(
        Settings {
            max: 2,
            ..Default::default()
        },
        NOW,
    )
    .unwrap();
    let first = b.h.add(cap("1"), NOW).unwrap().unwrap();
    b.h.toggle_pin(first).unwrap();
    for i in 2..=4 {
        b.h.add(cap(&i.to_string()), NOW + i).unwrap();
    }
    assert_eq!(texts(&b.h, "").len(), 3, "two clips plus the pinned one");
    assert!(!texts(&b.h, "").contains(&"2".to_string()));
}

#[test]
fn a_new_limit_reports_what_it_would_delete() {
    let mut b = new();
    for i in 0..5 {
        b.h.add(cap(&i.to_string()), NOW - i * DAY).unwrap();
    }
    let s = Settings {
        keep: Some(Period {
            n: 36,
            unit: Unit::Hours,
        }),
        ..Default::default()
    };
    assert_eq!(b.h.would_trim(&s, NOW), 3);
    assert_eq!(
        b.h.would_trim(
            &Settings {
                max: 1,
                ..Default::default()
            },
            NOW
        ),
        4
    );
    assert_eq!(
        b.h.would_trim(
            &Settings {
                keep: None,
                max: 100_000,
                ..Default::default()
            },
            NOW
        ),
        0
    );
    assert_eq!(texts(&b.h, "").len(), 5, "asking deletes nothing");
    b.h.set_settings(s, NOW).unwrap();
    assert_eq!(texts(&b.h, "").len(), 2);
}

#[test]
fn settings_out_of_range_are_refused() {
    let mut b = new();
    for s in [
        Settings {
            max: 0,
            ..Default::default()
        },
        Settings {
            max: 100_001,
            ..Default::default()
        },
        Settings {
            keep: Some(Period { n: 0, unit: Unit::Days }),
            ..Default::default()
        },
        Settings {
            keep: Some(Period {
                n: 1000,
                unit: Unit::Days,
            }),
            ..Default::default()
        },
        Settings {
            interval: 10,
            ..Default::default()
        },
    ] {
        assert!(b.h.set_settings(s, NOW).is_err());
    }
    assert_eq!(b.h.settings(), &Settings::default());
}

#[test]
fn settings_survive_a_restart() {
    let mut b = new();
    let s = Settings {
        max: 250,
        dense: false,
        ..Default::default()
    };
    b.h.set_settings(s.clone(), NOW).unwrap();
    assert_eq!(reopen(b).h.settings(), &s);
}

#[test]
fn app_names_are_off_unless_switched_on() {
    assert!(!Settings::default().app_names);
    let old: Settings = serde_json::from_str("{}").unwrap();
    assert!(!old.app_names);
}

#[test]
fn a_deleted_clip_can_come_back_for_a_moment() {
    let mut b = new();
    let id = b.h.add(cap("one"), NOW).unwrap().unwrap();
    b.h.add(cap("two"), NOW + 1).unwrap();
    b.h.toggle_pin(id).unwrap();
    b.h.remove(id, NOW + 2).unwrap();
    assert_eq!(texts(&b.h, ""), ["two"]);
    assert!(b.h.restore(NOW + 3).unwrap());
    let mut b = reopen(b);
    assert!(b.h.query(&Query::default()).iter().any(|c| c.text == "one" && c.pinned));
    b.h.remove(id, NOW + 4).unwrap();
    b.h.expire(NOW + 4 + UNDO_MS).unwrap();
    assert!(!b.h.restore(NOW + 4 + UNDO_MS).unwrap(), "too late");
}

#[test]
fn a_deleted_clip_leaves_nothing_in_the_write_ahead_log() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("t.db");
    let mut h = clipekho_core::history::History::open(&db, &clipekho_core::Key::from([7; 32])).unwrap();
    let clip = clipekho_core::history::Captured {
        payload: clipekho_core::Payload {
            text: Some("AKIAIOSFODNN7EXAMPLE".into()),
            ..Default::default()
        },
        ..Default::default()
    };
    h.add(clip, NOW).unwrap();
    let log = || std::fs::metadata(dir.path().join("t.db-wal")).map_or(0, |m| m.len());
    assert!(log() > 0);
    assert_eq!(h.expire(NOW + 10 * MIN).unwrap(), 1);
    assert_eq!(log(), 0);
}

#[test]
fn an_expired_secret_can_not_be_restored() {
    let mut b = new();
    let id = b.h.add(cap("AKIAIOSFODNN7EXAMPLE"), NOW).unwrap().unwrap();
    b.h.remove(id, NOW + 10 * MIN - 1).unwrap();
    assert!(!b.h.restore(NOW + 10 * MIN).unwrap());
}

#[test]
fn clearing_a_range_keeps_the_rest() {
    let mut b = new();
    for (t, d) in [("a", 0), ("b", 1), ("c", 2), ("kept", 1)] {
        b.h.add(cap(t), NOW - d * DAY).unwrap();
    }
    let kept = b.h.query(&Query {
        text: "kept".into(),
        ..Default::default()
    })[0]
        .id;
    b.h.toggle_pin(kept).unwrap();
    let mut c = Clear {
        from: NOW - DAY,
        to: NOW,
        kept: false,
    };
    assert_eq!(b.h.would_clear(&c), 1, "from is included, to is not");
    c.kept = true;
    assert_eq!(b.h.would_clear(&c), 2);
    c.kept = false;
    assert_eq!(b.h.clear(&c).unwrap(), 1);
    let mut left = texts(&reopen(b).h, "");
    left.sort();
    assert_eq!(left, ["a", "c", "kept"]);
}

#[test]
fn clearing_also_drops_the_pending_undo() {
    let mut b = new();
    let id = b.h.add(cap("one"), NOW).unwrap().unwrap();
    b.h.remove(id, NOW).unwrap();
    b.h.clear(&Clear {
        from: 0,
        to: i64::MAX,
        kept: true,
    })
    .unwrap();
    assert!(!b.h.restore(NOW).unwrap());
}

#[test]
fn lists_filter_clips_and_deleting_a_list_keeps_them() {
    let mut b = new();
    let list = b.h.add_list("Work", "#f2b134").unwrap();
    let id = b.h.add(cap("one"), NOW).unwrap().unwrap();
    b.h.add(cap("two"), NOW).unwrap();
    b.h.set_list(id, Some(list)).unwrap();
    let mut b = reopen(b);
    let q = Query {
        list: Some(list),
        ..Default::default()
    };
    assert_eq!(b.h.query(&q).len(), 1);
    b.h.remove_list(list).unwrap();
    assert_eq!(b.h.lists().len(), 0);
    assert_eq!(texts(&b.h, "").len(), 2);
    assert!(b.h.set_list(id, Some(list)).is_err(), "the list is gone");
}

#[test]
fn kinds_filter_clips() {
    let mut b = new();
    b.h.add(cap("https://tauri.app"), NOW).unwrap();
    b.h.add(cap("hello"), NOW).unwrap();
    let q = Query {
        kind: Some(Kind::Link),
        ..Default::default()
    };
    assert_eq!(b.h.query(&q).len(), 1);
}

#[test]
fn images_get_a_size_and_a_small_preview() {
    let mut png = Vec::new();
    let img = image::RgbaImage::from_pixel(1200, 600, image::Rgba([200, 10, 10, 255]));
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Bmp)
        .unwrap();
    let mut b = new();
    let c = Captured {
        payload: Payload {
            image: Some(png),
            ..Default::default()
        },
        ..Default::default()
    };
    let id = b.h.add(c, NOW).unwrap().unwrap();
    let b = reopen(b);
    let m = b.h.query(&Query::default())[0].clone();
    assert_eq!((m.kind, m.width, m.height), (Kind::Image, 1200, 600));
    let t = image::load_from_memory(&b.h.thumb(id).unwrap().unwrap()).unwrap();
    assert!(t.width() <= 640 && t.height() <= 640);
    assert!(
        b.h.payload(id).unwrap().image.unwrap().starts_with(b"\x89PNG"),
        "stored as PNG"
    );
}

#[test]
fn a_broken_image_is_ignored() {
    let mut b = new();
    let c = Captured {
        payload: Payload {
            image: Some(vec![1, 2, 3]),
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(b.h.add(c, NOW).unwrap(), None);
}

#[test]
fn long_text_is_shortened_in_the_list_only() {
    let mut b = new();
    let long = "é".repeat(100_000);
    let id = b.h.add(cap(&long), NOW).unwrap().unwrap();
    assert!(b.h.query(&Query::default())[0].text.len() < 40_000);
    assert_eq!(b.h.payload(id).unwrap().text.unwrap(), long);
}

#[test]
fn a_title_is_searchable_and_survives_copying_again() {
    let mut b = new();
    let id = b.h.add(cap("48213"), NOW).unwrap().unwrap();
    b.h.set_title(id, "  Order number ").unwrap();
    b.h.add(cap("48213"), NOW + 1).unwrap();
    let mut b = reopen(b);
    let hit = b.h.query(&Query {
        text: "order".into(),
        ..Default::default()
    });
    assert_eq!(hit[0].title.as_deref(), Some("Order number"));
    b.h.set_title(id, " ").unwrap();
    assert_eq!(b.h.query(&Query::default())[0].title, None);
}

#[test]
fn editing_changes_the_text_and_drops_old_formatting() {
    let mut b = new();
    let mut c = cap("hello");
    c.payload.html = Some("<b>hello</b>".into());
    let id = b.h.add(c, NOW).unwrap().unwrap();
    b.h.edit_text(id, "https://tauri.app", NOW).unwrap();
    let b = reopen(b);
    let p = b.h.payload(id).unwrap();
    assert_eq!((p.text.as_deref(), p.html), (Some("https://tauri.app"), None));
    let m = b.h.query(&Query::default())[0];
    assert_eq!((m.kind, m.rich), (Kind::Link, false));
}

#[test]
fn editing_into_a_secret_hides_it_and_starts_the_timer() {
    let mut b = new();
    let id = b.h.add(cap("hello"), NOW).unwrap().unwrap();
    // The clip is older than secrets may get
    let edited = NOW + 60 * MIN;
    b.h.edit_text(id, "AKIAIOSFODNN7EXAMPLE", edited).unwrap();
    assert!(!b.h.query(&Query::default())[0].text.contains("AKIA"));
    let mut b = reopen(b);
    assert_eq!(b.h.expire(edited + 9 * MIN).unwrap(), 0);
    assert_eq!(b.h.expire(edited + 10 * MIN).unwrap(), 1);
}

#[test]
fn blank_edits_and_edits_of_other_kinds_are_refused() {
    let mut b = new();
    let id = b.h.add(cap("hello"), NOW).unwrap().unwrap();
    assert!(b.h.edit_text(id, "  ", NOW).is_err());
    let f = Captured {
        payload: Payload {
            files: vec!["/a.txt".into()],
            ..Default::default()
        },
        ..Default::default()
    };
    let f = b.h.add(f, NOW).unwrap().unwrap();
    assert!(b.h.edit_text(f, "x", NOW).is_err());
}

#[test]
fn the_image_filter_also_finds_image_files() {
    let mut b = new();
    for f in ["/a/Beach.JPG", "/a/notes.md"] {
        b.h.add(
            Captured {
                payload: Payload {
                    files: vec![f.into()],
                    ..Default::default()
                },
                app: None,
                app_id: None,
                source: None,
                formats: vec![],
            },
            NOW,
        )
        .unwrap();
    }
    let names = |k| {
        b.h.query(&Query {
            kind: Some(k),
            ..Default::default()
        })
        .iter()
        .map(|m| m.files[0].clone())
        .collect::<Vec<_>>()
    };
    assert_eq!(names(Kind::Image), ["/a/Beach.JPG"]);
    assert_eq!(names(Kind::File).len(), 2);
}

#[test]
fn a_new_install_updates_itself_and_reopens_where_it_was() {
    let s = Settings::default();
    assert_eq!((s.updates, s.open_at, s.max), (Updates::Auto, OpenAt::Last, 5000));
}

#[test]
fn an_old_unlimited_history_becomes_the_largest_limit() {
    let mut v = serde_json::to_value(Settings::default()).unwrap();
    v["max"] = serde_json::Value::Null;
    assert_eq!(serde_json::from_value::<Settings>(v).unwrap().max, 100_000);
}

#[test]
fn everything_copied_in_1password_is_masked() {
    for app in ["com.1password.1password", "com.agilebits.onepassword7", "1Password.exe"] {
        let mut b = new();
        b.h.add(
            Captured {
                app_id: Some(app.into()),
                ..cap("correct horse")
            },
            NOW,
        )
        .unwrap();
        let m = b.h.query(&Query::default())[0].clone();
        assert_eq!((m.secret.as_deref(), m.text.as_str()), (Some("1Password"), ""), "{app}");
        assert_eq!(b.h.payload(m.id).unwrap().text.as_deref(), Some("correct horse"));
    }
}

#[test]
fn copies_from_the_1password_extension_are_masked_but_web_pages_are_not() {
    let mut b = new();
    let from = |source: &str, text: &str| Captured {
        source: Some(source.into()),
        ..cap(text)
    };
    b.h.add(
        from(
            "chrome-extension://aeblfdkhhhdcdjpifhhbdiojplfjncoa/popup/index.html",
            "hunter2",
        ),
        NOW,
    )
    .unwrap();
    b.h.add(
        from("https://example.com/aeblfdkhhhdcdjpifhhbdiojplfjncoa", "hello"),
        NOW + 1,
    )
    .unwrap();
    let secrets: Vec<_> = b.h.query(&Query::default()).iter().map(|m| m.secret.clone()).collect();
    assert_eq!(secrets, [None, Some("1Password".to_string())]);
}

#[test]
fn a_clip_tagged_by_1password_is_masked_whatever_app_is_in_front() {
    let mut b = new();
    b.h.add(
        Captured {
            formats: vec!["com.agilebits.onepassword".into()],
            ..cap("hunter2")
        },
        NOW,
    )
    .unwrap();
    assert_eq!(b.h.query(&Query::default())[0].secret.as_deref(), Some("1Password"));
}

#[test]
fn secrets_are_deleted_after_the_chosen_time() {
    use Secrets::*;
    for (secrets, minutes) in [
        (One, 1),
        (Two, 2),
        (Three, 3),
        (Five, 5),
        (Minutes, 10),
        (Hour, 60),
        (Custom, 25),
    ] {
        let s = Settings {
            secrets,
            secrets_minutes: 25,
            ..Default::default()
        };
        assert_eq!(s.secret_lifetime(), Some(minutes * MIN), "{secrets:?}");
    }
    assert_eq!(
        Settings {
            secrets: Never,
            ..Default::default()
        }
        .secret_lifetime(),
        None
    );
}

#[test]
fn a_custom_secret_time_is_from_one_minute_to_a_day() {
    let with = |secrets_minutes| {
        Settings {
            secrets: Secrets::Custom,
            secrets_minutes,
            ..Default::default()
        }
        .check()
        .is_ok()
    };
    assert!(with(1) && with(1440));
    assert!(!with(0) && !with(1441));
}
