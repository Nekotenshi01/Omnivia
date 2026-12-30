//! Lecture à la demande de tout ce qu’un fichier déclare sur lui-même.

use std::fs::File;
use std::io::{BufReader, Cursor, Read};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

use lofty::file::TaggedFileExt;
use lofty::tag::{Accessor, ItemValue};

use crate::jpeg::{Jpeg, APP1, APP13, PHOTOSHOP_ID, XMP_ID};
use crate::{clean, iptc, png, xmp, Fields, FileMetadata, Result, Tag};

/// Au-delà, seules les informations EXIF sont lues, sans charger le fichier.
const MAX_LOADED: u64 = 200 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Jpeg,
    Png,
    Audio,
    Other,
}

pub(crate) fn kind(path: &Path) -> Result<Kind> {
    let mut head = [0; 8];
    let read = File::open(path)?.read(&mut head)?;
    let head = &head[..read];
    Ok(if head.starts_with(&[0xFF, 0xD8]) {
        Kind::Jpeg
    } else if head.starts_with(b"\x89PNG") {
        Kind::Png
    } else {
        let extension = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase());
        match extension.as_deref() {
            Some("mp3" | "flac" | "m4a" | "ogg" | "opus") => Kind::Audio,
            _ => Kind::Other,
        }
    })
}

pub(crate) fn writable(kind: Kind) -> Vec<&'static str> {
    match kind {
        Kind::Jpeg | Kind::Png => vec!["title", "author", "description", "comment", "date"],
        Kind::Audio => vec!["title", "author", "comment", "date"],
        Kind::Other => Vec::new(),
    }
}

/// Texte d’une valeur EXIF, sans les guillemets de l’affichage.
fn exif_value(field: &exif::Field, exif: &exif::Exif) -> Option<String> {
    match &field.value {
        exif::Value::Ascii(parts) => clean(
            &parts
                .iter()
                .map(|p| String::from_utf8_lossy(p))
                .collect::<Vec<_>>()
                .join(" "),
        ),
        exif::Value::Undefined(bytes, _) if field.tag == exif::Tag::UserComment => {
            user_comment(bytes, exif.little_endian())
        }
        exif::Value::Undefined(bytes, _) if bytes.len() > 64 => None,
        _ => clean(&field.display_value().with_unit(exif).to_string()),
    }
}

/// Les huit premiers octets disent le codage du commentaire.
fn user_comment(bytes: &[u8], little_endian: bool) -> Option<String> {
    let (code, text) = bytes.split_at_checked(8)?;
    if code == b"UNICODE\0" {
        let units: Vec<u16> = text
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| {
                if little_endian {
                    u16::from_le_bytes([p[0], p[1]])
                } else {
                    u16::from_be_bytes([p[0], p[1]])
                }
            })
            .collect();
        clean(&String::from_utf16_lossy(&units))
    } else {
        clean(&String::from_utf8_lossy(text))
    }
}

fn exif_fields(exif: &exif::Exif, fields: &mut Fields, tags: &mut Vec<Tag>) {
    let get = |tag| {
        exif.get_field(tag, exif::In::PRIMARY)
            .and_then(|f| exif_value(f, exif))
    };
    fields.or(&Fields {
        title: None,
        author: get(exif::Tag::Artist),
        description: get(exif::Tag::ImageDescription),
        comment: get(exif::Tag::UserComment),
        date: get(exif::Tag::DateTimeOriginal)
            .or_else(|| get(exif::Tag::DateTime))
            .and_then(|d| omnivia_core::date::normalize(&d)),
    });
    for field in exif.fields().filter(|f| f.ifd_num == exif::In::PRIMARY) {
        if field.tag == exif::Tag::MakerNote {
            continue;
        }
        if let Some(value) = exif_value(field, exif) {
            tags.push(Tag {
                group: "exif",
                name: field.tag.to_string(),
                value,
            });
        }
    }
}

pub(crate) fn parse_exif(bytes: &[u8]) -> Option<exif::Exif> {
    exif::Reader::new()
        .read_from_container(&mut Cursor::new(bytes))
        .ok()
}

fn audio(path: &Path, fields: &mut Fields, tags: &mut Vec<Tag>) {
    let Ok(file) = lofty::read_from_path(path) else {
        return;
    };
    let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) else {
        return;
    };
    fields.or(&Fields {
        title: tag.title().and_then(|t| clean(&t)),
        author: tag.artist().and_then(|t| clean(&t)),
        description: None,
        comment: tag.comment().and_then(|t| clean(&t)),
        date: tag
            .date()
            .and_then(|d| omnivia_core::date::normalize(&d.to_string())),
    });
    tags.extend(tag.items().filter_map(|item| {
        let ItemValue::Text(value) = item.value() else {
            return None;
        };
        Some(Tag {
            group: "audio",
            name: format!("{:?}", item.key()),
            value: clean(value)?,
        })
    }));
}

fn contents(path: &Path, kind: Kind, data: &mut FileMetadata) -> Result<()> {
    let FileMetadata { fields, tags, .. } = data;
    if kind == Kind::Audio {
        audio(path, fields, tags);
        return Ok(());
    }
    if std::fs::metadata(path)?.len() > MAX_LOADED || kind == Kind::Other {
        let found = exif::Reader::new()
            .read_from_container(&mut BufReader::new(File::open(path)?))
            .ok();
        if let Some(found) = found {
            exif_fields(&found, fields, tags);
        }
        return Ok(());
    }
    let bytes = std::fs::read(path)?;
    if let Some(found) = parse_exif(&bytes) {
        exif_fields(&found, fields, tags);
    }
    // Ordre de préférence : EXIF, puis XMP, puis IPTC.
    if kind == Kind::Jpeg {
        if let Ok(jpeg) = Jpeg::parse(&bytes) {
            if let Some(packet) = jpeg.block(APP1, XMP_ID) {
                xmp::read(packet, fields, tags);
            }
            if let Some(block) = jpeg.block(APP13, PHOTOSHOP_ID) {
                iptc::read(block, fields, tags);
            }
        }
    } else if let Some(packet) = png::parse(&bytes).ok().as_deref().and_then(png::xmp) {
        xmp::read(packet, fields, tags);
    }
    Ok(())
}

pub fn read(path: &Path) -> Result<FileMetadata> {
    let kind = kind(path)?;
    let mut data = FileMetadata {
        writable: writable(kind),
        ..FileMetadata::default()
    };
    // Un fichier piégé ne doit pas arrêter l’application.
    catch_unwind(AssertUnwindSafe(|| contents(path, kind, &mut data)))
        .unwrap_or(Err(crate::Error::Unreadable))?;
    Ok(data)
}
