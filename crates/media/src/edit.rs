//! Retouche d’une image. L’original n’est jamais modifié : le résultat est
//! toujours un nouveau fichier.

use std::fs::{self, File};
use std::io::Cursor;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::{self, FilterType};
use image::{DynamicImage, RgbImage, RgbaImage};
use serde::Deserialize;

use crate::jpeg::{Jpeg, Segment, APP1, APP13, EXIF_ID, PHOTOSHOP_ID, XMP_ID};
use crate::thumb::{decode, oriented};
use crate::{Error, Result};

/// Plus grand côté accepté pour un redimensionnement.
const MAX_SIDE: u32 = 20_000;
const APP2: u8 = 0xE2;
const ICC_ID: &[u8] = b"ICC_PROFILE\0";

/// Zone gardée, en fractions de l’image déjà tournée et retournée.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Crop {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Les réglages vont de -100 à 100, la netteté de 0 à 100.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Edit {
    /// Quarts de tour vers la droite.
    pub turns: u8,
    pub flip_horizontal: bool,
    pub flip_vertical: bool,
    pub crop: Option<Crop>,
    pub brightness: i32,
    pub contrast: i32,
    pub saturation: i32,
    pub temperature: i32,
    pub exposure: i32,
    pub sharpness: i32,
    /// Largeur et hauteur finales.
    pub resize: Option<(u32, u32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Jpeg,
    Png,
    Webp,
    Tiff,
    Bmp,
}

impl Format {
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Webp => "webp",
            Self::Tiff => "tif",
            Self::Bmp => "bmp",
        }
    }

    fn codec(self) -> image::ImageFormat {
        match self {
            Self::Jpeg => image::ImageFormat::Jpeg,
            Self::Png => image::ImageFormat::Png,
            Self::Webp => image::ImageFormat::WebP,
            Self::Tiff => image::ImageFormat::Tiff,
            Self::Bmp => image::ImageFormat::Bmp,
        }
    }
}

/// Image décodée, gardée en mémoire pendant une retouche.
pub type Source = DynamicImage;

/// Partie de l’image (x, y, largeur, hauteur en fractions) prête à imprimer :
/// pixels BGRA sur fond blanc, avec leur largeur et leur hauteur.
#[must_use]
pub fn printable(image: DynamicImage, part: omnivia_core::print::Rect) -> (Vec<u8>, u32, u32) {
    let pixels = |fraction: f64, side: u32| (fraction.clamp(0.0, 1.0) * f64::from(side)) as u32;
    let x = pixels(part.x, image.width());
    let y = pixels(part.y, image.height());
    let width = pixels(part.width, image.width()).clamp(1, image.width() - x);
    let height = pixels(part.height, image.height()).clamp(1, image.height() - y);
    let flat = flatten(&image.crop_imm(x, y, width, height).into_rgba8());
    let bytes = flat
        .pixels()
        .flat_map(|p| [p[2], p[1], p[0], 255])
        .collect();
    (bytes, width, height)
}

/// L’image entière, dans son sens de prise de vue.
pub fn load(path: &Path) -> Result<DynamicImage> {
    catch_unwind(AssertUnwindSafe(|| {
        decode(path).map(|image| oriented(image, path))
    }))
    .ok()
    .flatten()
    .ok_or(Error::Unsupported)
}

fn geometry(mut image: DynamicImage, edit: &Edit) -> Result<DynamicImage> {
    image = match edit.turns % 4 {
        1 => image.rotate90(),
        2 => image.rotate180(),
        3 => image.rotate270(),
        _ => image,
    };
    if edit.flip_horizontal {
        image = image.fliph();
    }
    if edit.flip_vertical {
        image = image.flipv();
    }
    let Some(crop) = edit.crop else {
        return Ok(image);
    };
    let pixels = |fraction: f64, side: u32| {
        // Borné entre 0 et `side` : la conversion ne perd rien.
        (fraction.clamp(0.0, 1.0) * f64::from(side)).round() as u32
    };
    let x = pixels(crop.x, image.width());
    let y = pixels(crop.y, image.height());
    let width = pixels(crop.width, image.width()).min(image.width() - x);
    let height = pixels(crop.height, image.height()).min(image.height() - y);
    if width == 0 || height == 0 {
        return Err(Error::Unsupported);
    }
    Ok(image.crop_imm(x, y, width, height))
}

fn colors(image: &mut RgbaImage, edit: &Edit) {
    let level = |value: i32| f64::from(value.clamp(-100, 100));
    // L’exposition agit sur la lumière (linéaire), pas sur les valeurs codées.
    let gain = 2f64.powf(level(edit.exposure) / 50.0);
    let brightness = level(edit.brightness) * 1.275;
    let contrast = (100.0 + level(edit.contrast)) / 100.0;
    let warmth = level(edit.temperature) * 0.4;
    let saturation = (100.0 + level(edit.saturation)) / 100.0;
    let table: Vec<f64> = (0..256)
        .map(|value| {
            let linear = (f64::from(value) / 255.0).powf(2.2) * gain;
            let exposed = linear.min(1.0).powf(1.0 / 2.2) * 255.0;
            (exposed + brightness - 128.0) * contrast + 128.0
        })
        .collect();
    for pixel in image.pixels_mut() {
        let mut red = table[usize::from(pixel[0])] + warmth;
        let mut green = table[usize::from(pixel[1])];
        let mut blue = table[usize::from(pixel[2])] - warmth;
        let gray = 0.299 * red + 0.587 * green + 0.114 * blue;
        for value in [&mut red, &mut green, &mut blue] {
            *value = gray + (*value - gray) * saturation;
        }
        for (at, value) in [red, green, blue].into_iter().enumerate() {
            pixel[at] = value.round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Renforce les écarts avec une version floue de l’image.
fn sharpen(image: &mut RgbaImage, amount: i32) {
    let strength = f32::from(u8::try_from(amount.clamp(0, 100)).unwrap_or(0)) * 0.015;
    if strength == 0.0 {
        return;
    }
    let soft = imageops::blur(image, 1.0);
    for (pixel, blurred) in image.pixels_mut().zip(soft.pixels()) {
        for at in 0..3 {
            let value = f32::from(pixel[at]);
            let edge = value - f32::from(blurred[at]);
            pixel[at] = (value + edge * strength).round().clamp(0.0, 255.0) as u8;
        }
    }
}

fn adjust(image: DynamicImage, edit: &Edit) -> RgbaImage {
    let mut pixels = image.into_rgba8();
    colors(&mut pixels, edit);
    sharpen(&mut pixels, edit.sharpness);
    pixels
}

/// Toutes les retouches, à pleine taille.
pub fn apply(image: DynamicImage, edit: &Edit) -> Result<RgbaImage> {
    let mut pixels = adjust(geometry(image, edit)?, edit);
    if let Some((width, height)) = edit.resize {
        if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
            return Err(Error::Unsupported);
        }
        pixels = imageops::resize(&pixels, width, height, FilterType::Lanczos3);
    }
    Ok(pixels)
}

fn flatten(pixels: &RgbaImage) -> RgbImage {
    let mut flat = RgbaImage::from_pixel(pixels.width(), pixels.height(), [255; 4].into());
    imageops::overlay(&mut flat, pixels, 0, 0);
    DynamicImage::ImageRgba8(flat).into_rgb8()
}

/// Aperçu en JPEG, calculé sur une image d’abord réduite à `size` pixels. Le
/// redimensionnement demandé n’y paraît pas.
pub fn preview(source: DynamicImage, edit: &Edit, size: u32) -> Result<Vec<u8>> {
    let small = if source.width() > size || source.height() > size {
        source.thumbnail(size, size)
    } else {
        source
    };
    let pixels = adjust(geometry(small, edit)?, edit);
    let mut bytes = Vec::new();
    flatten(&pixels)
        .write_with_encoder(JpegEncoder::new_with_quality(&mut bytes, 85))
        .map_err(|_| Error::Unsupported)?;
    Ok(bytes)
}

/// Remet l’orientation EXIF à « normale » et retire la vignette intégrée, qui
/// montreraient sinon l’ancienne image.
fn upright(tiff: &mut [u8]) {
    let little = tiff.starts_with(b"II");
    let short = |b: &[u8], at: usize| {
        let pair = [*b.get(at)?, *b.get(at + 1)?];
        Some(usize::from(if little {
            u16::from_le_bytes(pair)
        } else {
            u16::from_be_bytes(pair)
        }))
    };
    let (Some(a), Some(b)) = (short(tiff, 4), short(tiff, 6)) else {
        return;
    };
    let first = if little { a + (b << 16) } else { (a << 16) + b };
    let Some(count) = short(tiff, first) else {
        return;
    };
    for entry in 0..count {
        let at = first + 2 + entry * 12;
        if short(tiff, at) == Some(0x0112) {
            if let Some(value) = tiff.get_mut(at + 8..at + 10) {
                value.copy_from_slice(&if little { [1, 0] } else { [0, 1] });
            }
        }
    }
    let next = first + 2 + count * 12;
    if let Some(offset) = tiff.get_mut(next..next + 4) {
        offset.fill(0);
    }
}

/// Recopie dans le nouveau JPEG les informations de l’original.
fn carry(original: &[u8], mut new: Jpeg) -> Result<Jpeg> {
    let old = Jpeg::parse(original)?;
    let kept = old.segments.into_iter().filter(|s| {
        (s.marker == APP1 && (s.data.starts_with(EXIF_ID) || s.data.starts_with(XMP_ID)))
            || (s.marker == APP2 && s.data.starts_with(ICC_ID))
            || (s.marker == APP13 && s.data.starts_with(PHOTOSHOP_ID))
    });
    let segments: Vec<Segment> = kept
        .map(|mut segment| {
            if segment.data.starts_with(EXIF_ID) {
                upright(&mut segment.data[EXIF_ID.len()..]);
            }
            segment
        })
        .collect();
    let after = new
        .segments
        .iter()
        .rposition(|s| s.marker == 0xE0)
        .map_or(0, |i| i + 1);
    new.segments.splice(after..after, segments);
    Ok(new)
}

/// Écrit le résultat dans `destination`, qui ne doit pas exister. Renvoie les
/// avertissements : `metadata_not_kept`, `transparency_lost`.
pub fn export(
    source: &Path,
    edit: &Edit,
    format: Format,
    destination: &Path,
) -> Result<Vec<&'static str>> {
    let image = load(source)?;
    let had_alpha = image.color().has_alpha();
    let pixels = apply(image, edit)?;
    let mut warnings = Vec::new();
    let from_jpeg = fs::read(source)
        .ok()
        .filter(|bytes| bytes.starts_with(&[0xFF, 0xD8]));
    let mut bytes = Cursor::new(Vec::new());
    if format == Format::Jpeg {
        if had_alpha && pixels.pixels().any(|p| p[3] < 255) {
            warnings.push("transparency_lost");
        }
        flatten(&pixels)
            .write_with_encoder(JpegEncoder::new_with_quality(&mut bytes, 92))
            .map_err(|_| Error::Unsupported)?;
    } else {
        let out = if had_alpha {
            DynamicImage::ImageRgba8(pixels)
        } else {
            DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(pixels).into_rgb8())
        };
        out.write_to(&mut bytes, format.codec())
            .map_err(|_| Error::Unsupported)?;
    }
    let mut bytes = bytes.into_inner();
    match from_jpeg {
        Some(original) if format == Format::Jpeg => {
            match Jpeg::parse(&bytes)
                .and_then(|new| carry(&original, new))
                .and_then(|new| new.build())
            {
                Ok(with) => bytes = with,
                Err(_) => warnings.push("metadata_not_kept"),
            }
        }
        _ => warnings.push("metadata_not_kept"),
    }
    create_new(destination, &bytes)?;
    Ok(warnings)
}

/// Le fichier n’apparaît sous son nom qu’une fois complet, et n’écrase rien.
fn create_new(destination: &Path, bytes: &[u8]) -> Result<()> {
    if fs::symlink_metadata(destination).is_ok() {
        return Err(Error::Io(std::io::ErrorKind::AlreadyExists.into()));
    }
    let temporary = destination.with_file_name(format!(
        ".omnivia-tmp-{}-{}",
        std::process::id(),
        destination
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
    ));
    let written = (|| -> Result<()> {
        let mut file = File::options()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        std::io::Write::write_all(&mut file, bytes)?;
        file.sync_all()?;
        #[cfg(windows)]
        omnivia_platform::fsops::rename_new(&temporary, destination)
            .map_err(|e| Error::Io(std::io::Error::other(e.to_string())))?;
        // Un lien échoue si le nom est pris, contrairement à un renommage.
        #[cfg(not(windows))]
        fs::hard_link(&temporary, destination)?;
        Ok(())
    })();
    let _ = fs::remove_file(&temporary);
    written
}
