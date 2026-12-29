//! What a copied file looks like. Files are read when shown and never stored in the history.
use std::fs::{self, File, Metadata};
use std::io::{Cursor, Read};
use std::path::Path;

use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageReader, Limits};

use crate::images::{THUMB, to_png};

const MAX_IMAGE: u64 = 50 * 1024 * 1024;
const MAX_TEXT: u64 = 200_000;

#[derive(Debug, PartialEq, Eq)]
pub enum Look {
    Image,
    Text(String),
    Folder,
    Missing,
    Other,
}

pub type Picture = (&'static str, Vec<u8>);

/// The second value is false for formats only the web view can decode
fn image_type(path: &Path) -> Option<(&'static str, bool)> {
    Some(match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => ("image/png", true),
        "jpg" | "jpeg" => ("image/jpeg", true),
        "gif" => ("image/gif", true),
        "webp" => ("image/webp", true),
        "bmp" => ("image/bmp", true),
        "tif" | "tiff" => ("image/tiff", true),
        "heic" | "heif" => ("image/heic", false),
        "avif" => ("image/avif", false),
        "svg" => ("image/svg+xml", false),
        "ico" => ("image/x-icon", false),
        _ => return None,
    })
}

/// By name only, so it never touches the disk
pub fn is_picture(path: &str) -> bool {
    image_type(Path::new(path)).is_some()
}

/// Reading a file that lives only in iCloud would download it
fn is_local(m: &Metadata) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt;
        const DATALESS: u32 = 0x4000_0000;
        return m.st_flags() & DATALESS == 0;
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = m;
        true
    }
}

pub fn look(path: &Path) -> Look {
    let Ok(m) = fs::metadata(path) else {
        return Look::Missing;
    };
    if m.is_dir() {
        return Look::Folder;
    }
    // Opening a pipe would wait forever
    if !m.is_file() || !is_local(&m) {
        return Look::Other;
    }
    if image_type(path).is_some() {
        return if m.len() <= MAX_IMAGE { Look::Image } else { Look::Other };
    }
    let mut b = Vec::new();
    if File::open(path)
        .and_then(|f| f.take(MAX_TEXT).read_to_end(&mut b))
        .is_err()
    {
        return Look::Other;
    }
    text(&b).map_or(Look::Other, Look::Text)
}

fn text(b: &[u8]) -> Option<String> {
    if let Some(rest) = b.strip_prefix(&[0xFF, 0xFE]) {
        return Some(String::from_utf16_lossy(
            &rest
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect::<Vec<_>>(),
        ));
    }
    let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b);
    // Control characters mean this is not text
    if b.iter().any(|c| matches!(c, 0..=8 | 14..=26 | 28..=31)) {
        return None;
    }
    Some(match std::str::from_utf8(b) {
        Ok(s) => s.into(),
        // Only the last letter is cut in half
        Err(e) if e.error_len().is_none() => String::from_utf8_lossy(&b[..e.valid_up_to()]).into(),
        Err(_) => String::from_utf8_lossy(b).into(),
    })
}

/// The pictures among copied files, to look for text in. Read one at a time, and big batches stop early.
pub fn pictures(paths: &[String]) -> impl Iterator<Item = Vec<u8>> + '_ {
    paths
        .iter()
        .filter_map(|p| read(Path::new(p)))
        .take(20)
        .map(|(_, _, b)| b)
}

fn read(path: &Path) -> Option<(&'static str, bool, Vec<u8>)> {
    let (mime, decodable) = image_type(path)?;
    let m = fs::metadata(path).ok()?;
    if !m.is_file() || !is_local(&m) || m.len() > MAX_IMAGE {
        return None;
    }
    Some((mime, decodable, fs::read(path).ok()?))
}

/// The whole image file
pub fn picture(path: &Path) -> Option<Picture> {
    let (mime, _, bytes) = read(path)?;
    // The Windows web view can't show TIFF
    if mime == "image/tiff" {
        return Some(("image/png", to_png(&decode(bytes)?)?));
    }
    Some((mime, bytes))
}

pub fn thumb(path: &Path) -> Option<Picture> {
    let (mime, decodable, bytes) = read(path)?;
    if !decodable {
        return Some((mime, bytes));
    }
    let img = decode(bytes)?;
    let small = if img.width() > THUMB || img.height() > THUMB {
        img.thumbnail(THUMB, THUMB)
    } else {
        img
    };
    Some(("image/png", to_png(&small)?))
}

fn decode(bytes: Vec<u8>) -> Option<DynamicImage> {
    let mut r = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(20_000);
    limits.max_image_height = Some(20_000);
    r.limits(limits);
    let mut d = r.into_decoder().ok()?;
    // Phone photos are often stored sideways
    let turn = d.orientation().unwrap_or(Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(d).ok()?;
    img.apply_orientation(turn);
    Some(img)
}

/// Suggests a file name from the first words of a text. It works on macOS and Windows.
pub fn new_name(text: &str) -> String {
    const LONGEST: usize = 40;
    let clean = |line: &str| {
        // A huge first line only needs its start
        let line: String = line
            .chars()
            .take(200)
            .map(|c| {
                if c.is_control() || r#"/\:*?"<>|"#.contains(c) {
                    ' '
                } else {
                    c
                }
            })
            .collect();
        line.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .trim_matches(['.', ' '])
            .to_string()
    };
    let mut name = text
        .lines()
        .take(100)
        .map(clean)
        .find(|n| !n.is_empty())
        .unwrap_or_else(|| "Text".into());
    if let Some((end, _)) = name.char_indices().nth(LONGEST) {
        // Prefer to stop between words
        let end = if name[end..].starts_with(' ') {
            end
        } else {
            name[..end].rfind(' ').unwrap_or(end)
        };
        name.truncate(end);
    }
    // Windows refuses these names, whatever the ending is
    let upper = name.split('.').next().unwrap_or_default().trim().to_uppercase();
    let numbered = |p| {
        upper
            .strip_prefix(p)
            .is_some_and(|n| n.len() == 1 && n != "0" && n.chars().all(|c| c.is_ascii_digit()))
    };
    if ["CON", "PRN", "AUX", "NUL"].contains(&upper.as_str()) || numbered("COM") || numbered("LPT") {
        name.insert_str(upper.len(), " text");
    }
    name.trim_end_matches(['.', ' ']).to_string() + ".txt"
}
