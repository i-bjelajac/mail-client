//! A picture of one's own as the app's icon (Settings › Appearance › App Icon › Choose
//! picture…): made into an icon as the others are (512 px, the system's shape and the Dock's
//! margin), and kept as `app-icon-custom.png` in the data folder.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use image::imageops::{self, FilterType};
use image::{DynamicImage, ImageFormat, RgbaImage};

/// An icon's picture, and the icon itself centred in it (`scripts/app-icons.py`).
const SIZE: u32 = 512;
const BODY: u32 = 412;
/// The largest file read, and the widest or tallest picture decoded.
const MOST_BYTES: u64 = 20 * 1024 * 1024;
const MOST_SIDE: u32 = 8192;

/// Why a file can't be the icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Unreadable,
    TooLarge,
    NotAPicture,
    NotSaved,
}

static PICTURE: Mutex<Option<Arc<Vec<u8>>>> = Mutex::new(None);

/// The icon made from the picture chosen, as a PNG; none before one is.
pub fn picture() -> Option<Arc<Vec<u8>>> {
    PICTURE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

fn path() -> Option<PathBuf> {
    crate::folders::data_file("app-icon-custom.png").filter(|_| crate::window_frame::kept())
}

/// Reads the one kept, as the app starts.
pub fn restore() {
    let kept = path().and_then(|path| std::fs::read(path).ok());
    *PICTURE.lock().unwrap_or_else(PoisonError::into_inner) = kept.map(Arc::new);
}

/// Makes the icon from the file at `from`. Blocking: off the main thread.
pub fn read(from: &Path) -> Result<Vec<u8>, Refused> {
    let size = std::fs::metadata(from).map_err(|_| Refused::Unreadable)?;
    if size.len() > MOST_BYTES {
        return Err(Refused::TooLarge);
    }
    made(&std::fs::read(from).map_err(|_| Refused::Unreadable)?)
}

/// Keeps `icon` (as `read` or a backup has it) for `app_icon` to show. Blocking, briefly.
pub fn keep(icon: Vec<u8>) -> Result<(), Refused> {
    if let Some(path) = path() {
        crate::folders::write_whole(&path, &icon).map_err(|_| Refused::NotSaved)?;
    }
    *PICTURE.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(icon));
    Ok(())
}

/// The icon from a picture's bytes. One with see-through corners has a shape of its own: it
/// is trimmed and fitted in the icon's place. Any other is cut to a square from its middle
/// and given the system's shape.
fn made(bytes: &[u8]) -> Result<Vec<u8>, Refused> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| Refused::NotAPicture)?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MOST_SIDE);
    limits.max_image_height = Some(MOST_SIDE);
    reader.limits(limits);
    let picture = reader.decode().map_err(|error| match error {
        image::ImageError::Limits(_) => Refused::TooLarge,
        _ => Refused::NotAPicture,
    })?;
    let picture = picture.to_rgba8();
    let mut icon = RgbaImage::new(SIZE, SIZE);
    let margin = i64::from((SIZE - BODY) / 2);
    let (w, h) = picture.dimensions();
    let clear = |x: u32, y: u32| picture.get_pixel(x, y)[3] < 128;
    if clear(0, 0) && clear(w - 1, 0) && clear(0, h - 1) && clear(w - 1, h - 1) {
        let (left, top, right, bottom) = drawn(&picture).ok_or(Refused::NotAPicture)?;
        let (w, h) = (right - left, bottom - top);
        let scale = BODY as f32 / w.max(h) as f32;
        let fit = |n: u32| ((n as f32 * scale).round() as u32).clamp(1, BODY);
        let part = imageops::crop_imm(&picture, left, top, w, h).to_image();
        let part = imageops::resize(&part, fit(w), fit(h), FilterType::Lanczos3);
        let at = |n: u32| margin + i64::from((BODY - n) / 2);
        imageops::overlay(&mut icon, &part, at(part.width()), at(part.height()));
    } else {
        let side = w.min(h);
        let square = imageops::crop_imm(&picture, (w - side) / 2, (h - side) / 2, side, side);
        let square = imageops::resize(&square.to_image(), BODY, BODY, FilterType::Lanczos3);
        imageops::overlay(&mut icon, &square, margin, margin);
        // The system's shape, from the app's own icon.
        let shape = image::load_from_memory_with_format(super::DEFAULT_LIGHT, ImageFormat::Png)
            .map_err(|_| Refused::NotAPicture)?
            .to_rgba8();
        for (pixel, shape) in icon.pixels_mut().zip(shape.pixels()) {
            pixel[3] = (u16::from(pixel[3]) * u16::from(shape[3]) / 255) as u8;
        }
    }
    let mut out = Vec::new();
    DynamicImage::ImageRgba8(icon)
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .map_err(|_| Refused::NotAPicture)?;
    Ok(out)
}

/// The part of `picture` that isn't see-through: left, top, and past its right and bottom.
fn drawn(picture: &RgbaImage) -> Option<(u32, u32, u32, u32)> {
    let mut found: Option<(u32, u32, u32, u32)> = None;
    for (x, y, _) in picture.enumerate_pixels().filter(|(_, _, p)| p[3] >= 128) {
        let (l, t, r, b) = found.unwrap_or((x, y, x + 1, y + 1));
        found = Some((l.min(x), t.min(y), r.max(x + 1), b.max(y + 1)));
    }
    found
}

/// The picture chosen as text, for a backup; and one from a backup, checked and made again.
pub fn for_backup() -> Option<String> {
    use base64::Engine as _;
    picture().map(|png| base64::engine::general_purpose::STANDARD.encode(png.as_slice()))
}

pub fn from_backup(text: &str) -> Option<Vec<u8>> {
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(text)
        .ok()?;
    made(&bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(picture: RgbaImage) -> Vec<u8> {
        let mut out = Vec::new();
        DynamicImage::ImageRgba8(picture)
            .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .unwrap();
        out
    }

    fn icon(picture: RgbaImage) -> RgbaImage {
        let icon = image::load_from_memory(&made(&png(picture)).unwrap()).unwrap();
        icon.to_rgba8()
    }

    #[test]
    fn a_photo_is_cut_square_and_given_the_systems_shape() {
        // Red at the sides, blue in the middle square.
        let icon = icon(RgbaImage::from_fn(900, 300, |x, _| {
            image::Rgba(if (300..600).contains(&x) {
                [0, 0, 255, 255]
            } else {
                [255, 0, 0, 255]
            })
        }));
        assert_eq!(icon.dimensions(), (SIZE, SIZE));
        assert_eq!(icon.get_pixel(256, 256).0, [0, 0, 255, 255]);
        assert!(icon.pixels().all(|p| p[0] < 40), "none of the sides");
        // The margin and the rounded corner are clear.
        assert_eq!(icon.get_pixel(10, 256)[3], 0);
        assert_eq!(icon.get_pixel(52, 52)[3], 0);
    }

    #[test]
    fn a_picture_with_its_own_shape_keeps_it_and_fills_the_icons_place() {
        let icon = icon(RgbaImage::from_fn(400, 400, |x, y| {
            let inside = (100..300).contains(&x) && (100..300).contains(&y);
            image::Rgba([0, 200, 0, if inside { 255 } else { 0 }])
        }));
        assert_eq!(drawn(&icon), Some((50, 50, 462, 462)));
    }

    #[test]
    fn what_is_no_picture_is_refused() {
        assert_eq!(made(b"not a picture"), Err(Refused::NotAPicture));
        let clear = png(RgbaImage::new(20, 20));
        assert_eq!(made(&clear), Err(Refused::NotAPicture));
        assert_eq!(read(Path::new("/no/such/file")), Err(Refused::Unreadable));
        assert!(from_backup("???").is_none());
    }
}
