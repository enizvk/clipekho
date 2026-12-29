use std::fs;

use clipekho_core::files::{self, Look, look, picture, thumb};

fn dir() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}
fn png(w: u32, h: u32) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(w, h)
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

#[test]
fn text_files_show_their_content() {
    let d = dir();
    let p = d.path().join("notes.md");
    fs::write(&p, "# Héllo\n- one").unwrap();
    assert_eq!(look(&p), Look::Text("# Héllo\n- one".into()));
}

#[test]
fn a_long_text_is_cut_without_breaking_a_letter() {
    let d = dir();
    let p = d.path().join("long.txt");
    fs::write(&p, "é".repeat(200_000)).unwrap();
    let Look::Text(t) = look(&p) else { panic!("not text") };
    assert!(t.len() < 250_000 && t.chars().all(|c| c == 'é'));
}

#[test]
fn windows_utf16_text_is_readable() {
    let d = dir();
    let p = d.path().join("a.txt");
    fs::write(&p, [0xFF, 0xFE, b'h', 0, b'i', 0]).unwrap();
    assert_eq!(look(&p), Look::Text("hi".into()));
}

#[test]
fn other_things_are_named_not_shown() {
    let d = dir();
    let p = d.path().join("app.bin");
    fs::write(&p, [1, 0, 2, 0, 0, 7]).unwrap();
    assert_eq!(look(&p), Look::Other);
    assert_eq!(look(d.path()), Look::Folder);
    assert_eq!(look(&d.path().join("gone.txt")), Look::Missing);
}

#[test]
fn images_are_found_by_name_in_any_case() {
    let d = dir();
    let p = d.path().join("Photo.PNG");
    fs::write(&p, png(4, 4)).unwrap();
    assert_eq!(look(&p), Look::Image);
    let (mime, bytes) = picture(&p).unwrap();
    assert_eq!((mime, bytes), ("image/png", png(4, 4)));
}

#[test]
fn thumbnails_are_small() {
    let d = dir();
    let p = d.path().join("big.png");
    fs::write(&p, png(3000, 1500)).unwrap();
    let (mime, bytes) = thumb(&p).unwrap();
    let t = image::load_from_memory(&bytes).unwrap();
    assert_eq!((mime, t.width(), t.height()), ("image/png", 640, 320));
}

#[test]
fn only_image_files_are_served_as_pictures() {
    let d = dir();
    let p = d.path().join("secret.txt");
    fs::write(&p, "secret").unwrap();
    assert!(picture(&p).is_none() && thumb(&p).is_none());
    let broken = d.path().join("broken.png");
    fs::write(&broken, "not a picture").unwrap();
    assert!(thumb(&broken).is_none());
}

#[test]
fn a_new_file_is_named_after_the_first_words() {
    for (text, name) in [
        ("Meeting notes\nShip it on Thursday", "Meeting notes.txt"),
        ("\n\n   # Plan: a/b \"test\"?\n", "# Plan a b test.txt"),
        ("..hidden", "hidden.txt"),
        ("", "Text.txt"),
        ("///", "Text.txt"),
        ("CON", "CON text.txt"),
        (
            "The quick brown fox jumps over the lazy dog and keeps running",
            "The quick brown fox jumps over the lazy.txt",
        ),
        ("Ünïcödé 日本語", "Ünïcödé 日本語.txt"),
    ] {
        assert_eq!(files::new_name(text), name, "{text:?}");
    }
    assert_eq!(
        files::new_name(&"x".repeat(500)).chars().count(),
        44,
        "one long word is cut"
    );
}
