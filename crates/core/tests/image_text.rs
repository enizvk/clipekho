use clipekho_core::Payload;
use clipekho_core::history::{Captured, History, Query};
use clipekho_core::{Key, Kind};
use tempfile::TempDir;

const NOW: i64 = 1_800_000_000_000;

fn png(shade: u8) -> Vec<u8> {
    let mut out = std::io::Cursor::new(vec![]);
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(8, 8, image::Rgb([shade; 3])))
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    out.into_inner()
}
fn open(dir: &TempDir) -> History {
    History::open(&dir.path().join("t.db"), &Key::from([7; 32])).unwrap()
}
fn copy(h: &mut History, shade: u8, at: i64) -> i64 {
    h.add(
        Captured {
            payload: Payload {
                image: Some(png(shade)),
                ..Default::default()
            },
            ..Default::default()
        },
        at,
    )
    .unwrap()
    .unwrap()
}
fn found(h: &History, text: &str) -> usize {
    h.query(&Query {
        text: text.into(),
        kind: Some(Kind::Image),
        ..Default::default()
    })
    .len()
}

#[test]
fn an_image_is_found_by_its_text_even_after_a_restart() {
    let dir = TempDir::new().unwrap();
    let mut h = open(&dir);
    let id = copy(&mut h, 10, NOW);
    assert_eq!(h.unread_image(), Some(id));
    h.set_image_text(id, "Invoice number 1042").unwrap();
    assert_eq!((h.unread_image(), found(&h, "invoice 1042")), (None, 1));
    drop(h);
    let h = open(&dir);
    assert_eq!((h.unread_image(), found(&h, "invoice")), (None, 1));
    let raw = std::fs::read(dir.path().join("t.db")).unwrap();
    assert!(
        !raw.windows(7).any(|w| w.eq_ignore_ascii_case(b"invoice")),
        "stored encrypted"
    );
}

#[test]
fn images_without_text_are_read_only_once_and_newest_first() {
    let dir = TempDir::new().unwrap();
    let mut h = open(&dir);
    let (old, new) = (copy(&mut h, 10, NOW), copy(&mut h, 200, NOW + 1));
    assert_eq!(h.unread_image(), Some(new));
    h.set_image_text(new, "").unwrap();
    assert_eq!(h.unread_image(), Some(old));
    h.set_image_text(old, "").unwrap();
    copy(&mut h, 10, NOW + 2);
    assert_eq!(h.unread_image(), None, "the same image again is not read twice");
}

#[test]
fn a_secret_in_a_screenshot_is_not_kept_as_text() {
    let dir = TempDir::new().unwrap();
    let mut h = open(&dir);
    let id = copy(&mut h, 10, NOW);
    h.set_image_text(id, "Password: s3cretPassw0rd").unwrap();
    assert_eq!((found(&h, "password"), found(&h, "s3cret")), (1, 0));
    assert_eq!(h.get(id).unwrap().image_text.as_deref(), Some("Password: [SECRET]"));
}

fn copy_files(h: &mut History, files: &[&str], at: i64) -> i64 {
    h.add(
        Captured {
            payload: Payload {
                files: files.iter().map(|f| f.to_string()).collect(),
                ..Default::default()
            },
            ..Default::default()
        },
        at,
    )
    .unwrap()
    .unwrap()
}

#[test]
fn a_copied_image_file_is_found_by_its_text() {
    let dir = TempDir::new().unwrap();
    let mut h = open(&dir);
    copy_files(&mut h, &["/tmp/notes.txt"], NOW);
    assert_eq!(h.unread_image(), None, "only pictures are read");
    let id = copy_files(&mut h, &["/tmp/notes.txt", "/tmp/Scan.PNG"], NOW + 1);
    assert_eq!(h.unread_image(), Some(id));
    h.set_image_text(id, "Invoice number 1042").unwrap();
    assert_eq!((h.unread_image(), found(&h, "invoice")), (None, 1));
}

#[test]
fn a_file_copied_again_is_read_again_because_it_may_have_changed() {
    let dir = TempDir::new().unwrap();
    let mut h = open(&dir);
    let id = copy_files(&mut h, &["/tmp/scan.png"], NOW);
    h.set_image_text(id, "old").unwrap();
    assert_eq!(copy_files(&mut h, &["/tmp/scan.png"], NOW + 1), id);
    assert_eq!(h.unread_image(), Some(id));
}

#[test]
fn pictures_are_read_from_disk_and_other_files_are_not() {
    let dir = TempDir::new().unwrap();
    let at = |n: &str| dir.path().join(n).to_string_lossy().into_owned();
    std::fs::write(at("a.png"), png(10)).unwrap();
    std::fs::write(at("b.txt"), "hello").unwrap();
    let files = [at("b.txt"), at("a.png"), at("gone.png")];
    assert_eq!(clipekho_core::files::pictures(&files).collect::<Vec<_>>(), [png(10)]);
}
