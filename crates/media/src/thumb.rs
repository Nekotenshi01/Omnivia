//! Miniature JPEG d’une image ; sous Windows, le système fournit les formats
//! qu’Omnivia ne décode pas (HEIC, vidéos…).

use lofty::file::TaggedFileExt;
use std::io::Cursor;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

use image::imageops;
use image::{DynamicImage, ImageReader, Limits};

use crate::{Error, Result};

pub(crate) fn decode(path: &Path) -> Option<DynamicImage> {
    let mut reader = ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    // Une image démesurée ne doit pas épuiser la mémoire.
    let mut limits = Limits::default();
    limits.max_alloc = Some(384 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().ok()
}

/// Sens de prise de vue déclaré par l’appareil (EXIF « Orientation »).
pub(crate) fn oriented(image: DynamicImage, path: &Path) -> DynamicImage {
    let orientation = std::fs::File::open(path)
        .ok()
        .and_then(|file| {
            exif::Reader::new()
                .read_from_container(&mut std::io::BufReader::new(file))
                .ok()
        })
        .and_then(|e| {
            e.get_field(exif::Tag::Orientation, exif::In::PRIMARY)?
                .value
                .get_uint(0)
        });
    match orientation {
        Some(2) => image.fliph(),
        Some(3) => image.rotate180(),
        Some(4) => image.flipv(),
        Some(5) => image.rotate90().fliph(),
        Some(6) => image.rotate90(),
        Some(7) => image.rotate270().fliph(),
        Some(8) => image.rotate270(),
        _ => image,
    }
}

#[cfg(windows)]
fn system(path: &Path, size: u32) -> Option<DynamicImage> {
    let size = i32::try_from(size).ok()?;
    let (width, height, data) = omnivia_platform::thumbs::rgba(path, size).ok()?;
    image::RgbaImage::from_raw(width, height, data).map(DynamicImage::ImageRgba8)
}

#[cfg(not(windows))]
fn system(_path: &Path, _size: u32) -> Option<DynamicImage> {
    None
}

fn load(path: &Path, size: u32, system_first: bool) -> Option<DynamicImage> {
    let ours = || decode(path).map(|image| oriented(image, path));
    let theirs = || system(path, size);
    if system_first {
        theirs().or_else(ours)
    } else {
        ours().or_else(theirs)
    }
}

fn encode(path: &Path, size: u32, system_first: bool) -> Result<Vec<u8>> {
    let image = catch_unwind(AssertUnwindSafe(|| load(path, size, system_first)))
        .ok()
        .flatten()
        .ok_or(Error::Unsupported)?;
    let small = if image.width() > size || image.height() > size {
        image.thumbnail(size, size)
    } else {
        image
    };
    // Le JPEG n’a pas de transparence : fond blanc.
    let rgba = small.to_rgba8();
    let mut flat = image::RgbaImage::from_pixel(rgba.width(), rgba.height(), [255; 4].into());
    imageops::overlay(&mut flat, &rgba, 0, 0);
    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(flat)
        .to_rgb8()
        .write_to(&mut out, image::ImageFormat::Jpeg)
        .map_err(|_| Error::Unsupported)?;
    Ok(out.into_inner())
}

/// Image d’au plus `size` pixels de côté.
pub fn thumbnail(path: &Path, size: u32) -> Result<Vec<u8>> {
    encode(path, size, raw(path))
}

/// Version affichable d’un format que la WebView ne lit pas (TIFF, HEIC, RAW).
pub fn rendition(path: &Path) -> Result<Vec<u8>> {
    encode(path, 4096, raw(path))
}

/// Un RAW ou un HEIC contient souvent une petite image qu’il ne faut pas prendre
/// pour la photo : le codec de Windows passe en premier.
fn raw(path: &Path) -> bool {
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase());
    matches!(
        extension.as_deref(),
        Some("heic" | "heif" | "cr2" | "cr3" | "nef" | "arw" | "dng" | "orf" | "rw2" | "raf")
    )
}

/// Pochette enregistrée dans un fichier audio, réduite à `size` pixels.
pub fn cover(path: &Path, size: u32) -> Result<Vec<u8>> {
    let file = lofty::read_from_path(path).map_err(|_| Error::Unreadable)?;
    let picture = file
        .tags()
        .iter()
        .flat_map(|tag| tag.pictures())
        .next()
        .ok_or(Error::Unsupported)?;
    shrink(picture.data(), size)
}

/// Réduit une image déjà en mémoire, en JPEG d’au plus `size` pixels de côté.
pub fn shrink(image: &[u8], size: u32) -> Result<Vec<u8>> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(image)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().map_err(|_| Error::Unreadable)?;
    let mut bytes = Vec::new();
    image
        .thumbnail(size, size)
        .to_rgb8()
        .write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(
            &mut bytes, 85,
        ))
        .map_err(|_| Error::Unreadable)?;
    Ok(bytes)
}
