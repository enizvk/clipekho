use clipekho_core::settings::{Settings, Style};
use clipekho_core::transfer::{export, import};

fn with(change: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    let mut v: serde_json::Value = serde_json::from_slice(&export(&Settings::default())).unwrap();
    change(&mut v);
    serde_json::to_vec(&v).unwrap()
}

#[test]
fn exported_settings_come_back_the_same() {
    let mut s = Settings { style: Style::Cards, max: 100_000, ..Default::default() };
    s.exclusions.files.push("*.jpg".into());
    assert_eq!(import(&export(&s), &Settings::default()).unwrap(), s);
}

#[test]
fn things_about_this_computer_stay_here() {
    let there = Settings { last_list: Some((5.0, 5.0)), cards_width: Some(700.0), list_width: Some(500.0), paused: true, ..Default::default() };
    let here = Settings { last_list: Some((9.0, 9.0)), cards_width: Some(1200.0), ..Default::default() };
    assert!(!String::from_utf8(export(&there)).unwrap().contains("lastList"));
    let s = import(&export(&there), &here).unwrap();
    assert_eq!((s.last_list, s.cards_width, s.list_width, s.paused), (Some((9.0, 9.0)), Some(1200.0), None, false));
}

#[test]
fn missing_settings_get_their_default() {
    let s = import(&with(|v| { v["settings"].as_object_mut().unwrap().remove("interval"); }), &Settings::default()).unwrap();
    assert_eq!(s.interval, 250);
}

#[test]
fn other_files_are_refused() {
    for b in [&b"not json"[..], b"{}", b"{\"settings\":{}}", b"[]"] { assert!(import(b, &Settings::default()).is_err()); }
    assert!(import(&with(|v| v["version"] = 2.into()), &Settings::default()).is_err(), "made by a newer version");
}

#[test]
fn bad_values_are_refused() {
    let bad: [fn(&mut serde_json::Value); 8] = [
        |v| v["settings"]["interval"] = 1.into(),
        |v| v["settings"]["scale"] = 900.into(),
        |v| v["settings"]["fontSize"] = 90.into(),
        |v| v["settings"]["style"] = "neon".into(),
        |v| v["settings"]["keys"]["pin"] = "k".into(),
        |v| v["settings"]["keys"]["pin"] = "mod+r".into(),
        |v| v["settings"]["exclusions"]["files"] = serde_json::json!(["*"]),
        |v| v["settings"]["exclusions"]["content"] = serde_json::json!([{ "on": false, "name": "x", "kind": "regex", "value": "(" }]),
    ];
    for (i, b) in bad.into_iter().enumerate() { assert!(import(&with(b), &Settings::default()).is_err(), "case {i}"); }
}

#[test]
fn files_from_before_the_rename_still_import() {
    assert!(String::from_utf8(export(&Settings::default())).unwrap().contains("\"Clipekho\""));
    assert!(import(&with(|v| v["app"] = "ekClipboard".into()), &Settings::default()).is_ok());
    assert!(import(&with(|v| v["app"] = "Ekho".into()), &Settings::default()).is_ok());
    assert!(import(&with(|v| v["app"] = "Other".into()), &Settings::default()).is_err());
}

#[test]
fn settings_from_before_the_font_size_get_the_normal_one() {
    let s = import(&with(|v| { v["settings"].as_object_mut().unwrap().remove("fontSize"); }), &Settings::default()).unwrap();
    assert_eq!(s.font_size, 15);
}
