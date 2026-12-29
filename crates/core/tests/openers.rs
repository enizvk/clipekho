use clipekho_core::openers::{choices, type_of};
use clipekho_core::settings::{Opener, Settings};
use clipekho_core::transfer::{export, import};

fn app(name: &str) -> Opener {
    Opener {
        path: format!("/Applications/{name}.app"),
        name: name.into(),
    }
}
fn names(all: &[Opener]) -> Vec<&str> {
    all.iter().map(|a| a.name.as_str()).collect()
}

#[test]
fn the_default_app_is_offered_until_you_pick_another() {
    let c = choices(Some(app("Code")), vec![app("Xcode"), app("Code"), app("edit")], None);
    assert_eq!(c.last, Some(app("Code")));
    assert_eq!(names(&c.others), ["edit", "Xcode"]);
    let c = choices(Some(app("Code")), vec![app("Xcode")], Some(app("Xcode")));
    assert_eq!((c.last, c.default), (Some(app("Xcode")), Some(app("Code"))));
}

#[test]
fn an_app_picked_by_hand_stays_in_the_list() {
    let c = choices(None, vec![app("Zed")], Some(app("Mine")));
    assert_eq!(names(&c.others), ["Mine", "Zed"]);
}

#[test]
fn each_file_type_is_remembered_on_its_own() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(type_of("/a/b.CS"), "cs");
    assert_eq!(type_of("/a/Makefile"), "");
    assert_eq!(type_of(dir.path().to_str().unwrap()), "/");
}

#[test]
fn a_settings_file_can_never_bring_an_app_to_open() {
    let mine = Settings {
        open_with: [("cs".to_string(), app("Code"))].into(),
        ..Default::default()
    };
    let bad = Settings {
        open_with: [("cs".to_string(), app("Evil"))].into(),
        ..Default::default()
    };
    assert!(!String::from_utf8(export(&bad)).unwrap().contains("Evil"));
    let file = String::from_utf8(export(&bad)).unwrap().replacen(
        "\"settings\": {",
        "\"settings\": { \"openWith\": { \"cs\": { \"path\": \"/x\", \"name\": \"Evil\" } },",
        1,
    );
    assert_eq!(import(file.as_bytes(), &mine).unwrap().open_with, mine.open_with);
}
