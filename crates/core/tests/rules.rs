use clipekho_core::rules::{AppRule, ContentRule, Exclusions, Filter, Peek, RuleKind, RuleProblem, tidy_glob};
use clipekho_core::{Kind, Payload};

fn none() -> Exclusions {
    let mut e = Exclusions::default();
    e.apps.clear();
    e
}
fn filter(e: &Exclusions) -> Filter {
    Filter::new(e, "/Users/me").unwrap()
}
fn text(s: &str) -> Payload {
    Payload {
        text: Some(s.into()),
        ..Default::default()
    }
}
fn files(f: &[&str]) -> Payload {
    Payload {
        files: f.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    }
}
fn content(kind: RuleKind, value: &str) -> Exclusions {
    let mut e = none();
    e.content.push(ContentRule {
        on: true,
        name: "r".into(),
        kind,
        value: value.into(),
    });
    e
}

#[test]
fn clips_up_to_200_mb_are_saved_by_default() {
    assert_eq!(Exclusions::default().other.max, 200);
}

#[test]
fn private_and_temporary_clips_are_skipped_by_default() {
    let f = filter(&none());
    assert!(f.skips_peek(&Peek {
        concealed: true,
        ..Default::default()
    }));
    assert!(f.skips_peek(&Peek {
        transient: true,
        ..Default::default()
    }));
    assert!(!f.skips_peek(&Peek {
        remote: true,
        ..Default::default()
    }));
    assert!(!f.skips_peek(&Peek::default()));
}

#[test]
fn an_app_rule_works_only_while_it_is_on() {
    let mut e = none();
    e.apps.push(AppRule {
        id: "com.x.Vault".into(),
        name: "Vault".into(),
        on: true,
    });
    let peek = Peek {
        app: Some("com.x.vault".into()),
        ..Default::default()
    };
    assert!(filter(&e).skips_peek(&peek));
    e.apps[0].on = false;
    assert!(!filter(&e).skips_peek(&peek));
}

#[test]
fn password_managers_are_listed_but_off_until_the_user_turns_them_on() {
    let mut e = Exclusions::default();
    let off = filter(&e);
    e.apps.iter_mut().for_each(|a| a.on = true);
    let f = filter(&e);
    // Each system names apps its own way, as its front_app reports them
    let ids = if cfg!(windows) {
        ["1Password.exe", "bitwarden.exe", "keepassxc.exe"]
    } else {
        [
            "com.1password.1password",
            "com.bitwarden.desktop",
            "org.keepassxc.keepassxc",
        ]
    };
    for id in ids {
        let peek = Peek {
            app: Some(id.into()),
            ..Default::default()
        };
        assert!(!off.skips_peek(&peek) && f.skips_peek(&peek), "{id}");
    }
}

#[test]
fn file_patterns_ignore_case_and_any_match_skips_the_clip() {
    let mut e = none();
    e.files = vec!["*.jpg".into(), "draft-?".into()];
    let f = filter(&e);
    assert!(f.skips(Kind::File, &files(&["/a/Photo.JPG"])));
    assert!(f.skips(Kind::File, &files(&["/a/ok.txt", "/a/b.jpg"])));
    assert!(f.skips(Kind::File, &files(&["/a/draft-1"])));
    assert!(!f.skips(Kind::File, &files(&["/a/draft-12"])));
    assert!(!f.skips(Kind::File, &files(&["/a.jpg/x.jpeg"])));
    assert!(!f.skips(Kind::File, &files(&["/a/fooXjpg"])));
}

#[test]
fn short_patterns_are_completed() {
    assert_eq!(tidy_glob(" jpg "), Ok("*.jpg".into()));
    assert_eq!(tidy_glob(".heic"), Ok("*.heic".into()));
    assert_eq!(tidy_glob("notes.txt"), Ok("notes.txt".into()));
    assert_eq!(tidy_glob("draft-*"), Ok("draft-*".into()));
    assert_eq!(tidy_glob("*.*"), Err(RuleProblem::MatchesAll));
    assert_eq!(tidy_glob("  "), Err(RuleProblem::Empty));
}

#[test]
fn whole_kinds_can_be_skipped() {
    let mut e = none();
    e.kinds = vec![Kind::Image];
    let f = filter(&e);
    assert!(f.skips(Kind::Image, &Payload::default()));
    assert!(!f.skips(Kind::Text, &text("hi")));
}

#[test]
fn a_folder_rule_covers_only_that_folder() {
    let f = filter(&content(RuleKind::Path, "~/Private/../Secret"));
    assert!(f.skips(Kind::File, &files(&["/Users/me/Secret/deep/a.txt"])));
    assert!(f.skips(Kind::File, &files(&["/Users/me/Other/../secret/a.txt"])));
    assert!(!f.skips(Kind::File, &files(&["/Users/me/Secret2/a.txt"])));
}

#[test]
fn text_and_pattern_rules_check_text() {
    assert!(filter(&content(RuleKind::Text, "Confidential")).skips(Kind::Text, &text("very CONFIDENTIAL")));
    let otp = filter(&content(RuleKind::Regex, r"^\d{6}$"));
    assert!(otp.skips(Kind::Text, &text("123456")));
    assert!(!otp.skips(Kind::Text, &text("1234567")));
}

#[test]
fn a_format_rule_checks_clipboard_types() {
    let f = filter(&content(RuleKind::Format, "com.example.phone"));
    assert!(f.skips_peek(&Peek {
        formats: vec!["com.example.phone".into()],
        ..Default::default()
    }));
    assert!(!f.skips_peek(&Peek {
        formats: vec!["public.text".into()],
        ..Default::default()
    }));
}

#[test]
fn bad_patterns_are_rejected() {
    let bad = |v: &str| Filter::new(&content(RuleKind::Regex, v), "/").err();
    assert_eq!(bad("(oops"), Some(RuleProblem::Invalid));
    assert_eq!(bad(".*"), Some(RuleProblem::MatchesAll));
    assert_eq!(bad(""), Some(RuleProblem::Empty));
}

#[test]
fn blank_short_and_large_clips_are_skipped() {
    let mut e = none();
    let f = filter(&e);
    assert!(f.skips(Kind::Text, &text(" \n\t")));
    assert!(!f.skips(Kind::Text, &text("a")));
    e.other.min = 3;
    e.other.max = 10;
    let f = filter(&e);
    assert!(f.skips(Kind::Text, &text(" ab ")));
    assert!(!f.skips(Kind::Text, &text("abc")));
    assert!(f.skips(Kind::Text, &text(&"x".repeat(10 * 1024 * 1024 + 1))));
    // Length limits are about text only
    assert!(!f.skips(Kind::File, &files(&["/a"])));
}

#[test]
fn private_clips_from_1password_are_let_through_to_be_masked() {
    let f = filter(&Exclusions::default());
    let tagged = Peek {
        concealed: true,
        formats: vec!["com.agilebits.onepassword".into()],
        ..Default::default()
    };
    assert!(!f.skips_peek(&tagged));
    assert!(!f.skips_peek(&Peek {
        concealed: true,
        app: Some("1Password.exe".into()),
        ..Default::default()
    }));
    assert!(f.skips_peek(&Peek {
        concealed: true,
        app: Some("com.other.vault".into()),
        ..Default::default()
    }));
}
