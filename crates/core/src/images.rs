use std::io::Cursor;

use image::{DynamicImage, ImageFormat, ImageReader, Limits};

pub(crate) const THUMB: u32 = 640;

pub struct Ready {
    pub png: Vec<u8>,
    pub thumb: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Turns TIFF, BMP and so on into PNG and makes a small preview. None if it cannot be decoded.
pub fn prepare(bytes: Vec<u8>) -> Option<Ready> {
    let mut r = ImageReader::new(Cursor::new(&bytes)).with_guessed_format().ok()?;
    let format = r.format()?;
    // A tiny file can claim a huge picture, so cap the size
    let mut limits = Limits::default();
    limits.max_image_width = Some(20_000);
    limits.max_image_height = Some(20_000);
    r.limits(limits);
    let img = r.decode().ok()?;
    let (width, height) = (img.width(), img.height());
    let thumb = if width > THUMB || height > THUMB {
        to_png(&img.thumbnail(THUMB, THUMB))?
    } else {
        to_png(&img)?
    };
    let png = if format == ImageFormat::Png {
        bytes
    } else {
        to_png(&img)?
    };
    Some(Ready {
        png,
        thumb,
        width,
        height,
    })
}

pub(crate) fn to_png(img: &DynamicImage) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png).ok()?;
    Some(out)
}

/// Windows apps often paste only BMP
pub fn to_bmp(png: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    image::load_from_memory(png)
        .ok()?
        .to_rgb8()
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Bmp)
        .ok()?;
    Some(out)
}
