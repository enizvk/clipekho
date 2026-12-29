use clipekho_core::settings::{Settings, Style};
use clipekho_core::transfer::{export, import};

fn with(change: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    let mut v: serde_json::Value = serde_json::from_slice(&export(&Settings::default())).unwrap();
    change(&mut v);
    serde_json::to_vec(&v).unwrap()
}

#[test]
fn exported_settings_come_back_the_same() {
    let mut s = Settings {
        style: Style::Cards,
        max: 100_000,
        ..Default::default()
    };
    s.exclusions.files.push("*.jpg".into());
    assert_eq!(import(&export(&s), &Settings::default()).unwrap(), s);
}

#[test]
fn things_about_this_computer_stay_here() {
    let there = Settings {
        last_list: Some((5.0, 5.0)),
        cards_width: Some(700.0),
        list_width: Some(500.0),
        paused: true,
        ..Default::default()
    };
    let here = Settings {
        last_list: Some((9.0, 9.0)),
        cards_width: Some(1200.0),
        ..Default::default()
    };
    assert!(!String::from_utf8(export(&there)).unwrap().contains("lastList"));
    let s = import(&export(&there), &here).unwrap();
    assert_eq!(
        (s.last_list, s.cards_width, s.list_width, s.paused),
        (Some((9.0, 9.0)), Some(1200.0), None, false)
    );
}

#[test]
fn missing_settings_get_their_default() {
    let s = import(
        &with(|v| {
            v["settings"].as_object_mut().unwrap().remove("interval");
        }),
        &Settings::default(),
    )
    .unwrap();
    assert_eq!(s.interval, 250);
}

#[test]
fn other_files_are_refused() {
    for b in [&b"not json"[..], b"{}", b"{\"settings\":{}}", b"[]"] {
        assert!(import(b, &Settings::default()).is_err());
    }
    assert!(
        import(&with(|v| v["version"] = 2.into()), &Settings::default()).is_err(),
        "made by a newer version"
    );
}

#[test]
fn bad_values_are_refused() {
    let bad: [fn(&mut serde_json::Value); 11] = [
        |v| v["settings"]["interval"] = 1.into(),
        |v| v["settings"]["scale"] = 900.into(),
        |v| v["settings"]["fontSize"] = 90.into(),
        |v| v["settings"]["opacity"] = 10.into(),
        |v| v["settings"]["font"] = "Arial\", url(x)".into(),
        |v| v["settings"]["font"] = "x".repeat(101).into(),
        |v| v["settings"]["style"] = "neon".into(),
        |v| v["settings"]["keys"]["pin"] = "k".into(),
        |v| v["settings"]["keys"]["pin"] = "mod+r".into(),
        |v| v["settings"]["exclusions"]["files"] = serde_json::json!(["*"]),
        |v| {
            v["settings"]["exclusions"]["content"] =
                serde_json::json!([{ "on": false, "name": "x", "kind": "regex", "value": "(" }])
        },
    ];
    for (i, b) in bad.into_iter().enumerate() {
        assert!(import(&with(b), &Settings::default()).is_err(), "case {i}");
    }
}

#[test]
fn files_from_before_the_rename_still_import() {
    assert!(
        String::from_utf8(export(&Settings::default()))
            .unwrap()
            .contains("\"Clipekho\"")
    );
    assert!(import(&with(|v| v["app"] = "ekClipboard".into()), &Settings::default()).is_ok());
    assert!(import(&with(|v| v["app"] = "Ekho".into()), &Settings::default()).is_ok());
    assert!(import(&with(|v| v["app"] = "Other".into()), &Settings::default()).is_err());
}

#[test]
fn settings_from_before_the_font_size_get_the_normal_one() {
    let s = import(
        &with(|v| {
            v["settings"].as_object_mut().unwrap().remove("fontSize");
        }),
        &Settings::default(),
    )
    .unwrap();
    assert_eq!(s.font_size, 15);
}

#[test]
fn older_settings_get_a_frosted_panel_that_is_easy_to_read() {
    let s = import(
        &with(|v| {
            let s = v["settings"].as_object_mut().unwrap();
            s.remove("frosted");
            s.remove("opacity");
        }),
        &Settings::default(),
    )
    .unwrap();
    assert_eq!((s.frosted, s.opacity), (true, if cfg!(windows) { 80 } else { 50 }));
}

#[test]
fn settings_from_before_fonts_use_the_system_font() {
    let s = import(
        &with(|v| {
            v["settings"].as_object_mut().unwrap().remove("font");
        }),
        &Settings::default(),
    )
    .unwrap();
    assert_eq!(s.font, "");
    let s = import(
        &with(|v| v["settings"]["font"] = "Avenir Next".into()),
        &Settings::default(),
    )
    .unwrap();
    assert_eq!(s.font, "Avenir Next");
}

#[test]
fn an_import_says_which_privacy_choices_get_weaker() {
    use clipekho_core::settings::{Action, Secrets};
    use clipekho_core::transfer::weaker;
    let now = Settings::default();
    assert!(weaker(&now, &now).is_empty());
    let mut new = now.clone();
    new.hide_from_capture = false;
    new.exclusions.other.concealed = false;
    new.secrets = Secrets::Hour;
    new.formats.insert("card".into(), Action::Off);
    assert_eq!(
        weaker(&now, &new),
        [
            "Hide during screen sharing: off",
            "Private clips: saved",
            "Hidden clips: kept longer",
            "Card number: shown",
        ]
    );
    assert!(weaker(&new, &now).is_empty(), "stricter is fine");
    let mut strict = now.clone();
    strict.exclusions.apps[0].on = true;
    strict.exclusions.files.push("*.pem".into());
    assert_eq!(weaker(&strict, &now), ["Exclusions: fewer rules"]);
}

#[test]
fn a_change_touches_only_its_own_settings() {
    let now = Settings {
        paused: true,
        ..Settings::default()
    };
    let part = |t: &str| serde_json::from_str(t).unwrap();
    let new = now.with(part(r#"{"opacity": 80, "keep": null}"#)).unwrap();
    assert_eq!((new.paused, new.opacity, new.keep), (true, 80, None));
    assert!(now.with(part(r#"{"opacity": "high"}"#)).is_err());
    // Solid is the top of the Windows slider
    let solid = Settings { opacity: 100, ..now };
    assert!(solid.check().is_ok());
}
