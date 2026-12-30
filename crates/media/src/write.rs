//! Écriture dans le fichier, seulement à la demande. La copie modifiée est
//! relue et comparée avant de remplacer l’original, qui est d’abord sauvegardé.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use lofty::config::WriteOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::tag::{Accessor, Tag, TagExt};

use crate::jpeg::{Jpeg, APP1, APP13, EXIF_ID, PHOTOSHOP_ID, XMP_ID};
use crate::read::{kind, parse_exif, writable, Kind};
use crate::{iptc, png, tiff, xmp, Error, Fields, Result};

/// Champs réellement écrits et avertissements à montrer.
#[derive(Debug, Default, serde::Serialize)]
pub struct Written {
    pub backup: PathBuf,
    /// `truncated`, `description_unsupported` ou `png_exif_kept`.
    pub warnings: Vec<&'static str>,
}

/// Copie de travail à côté de l’original ; supprimée si elle ne sert pas.
struct Temporary(PathBuf);

impl Temporary {
    fn beside(path: &Path) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let extension = path.extension().map(|e| e.to_string_lossy().into_owned());
        Self(path.with_file_name(format!(
            ".omnivia-tmp-{}-{}.{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            extension.unwrap_or_default(),
        )))
    }
}

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn stamp(path: &Path) -> std::io::Result<(u64, SystemTime)> {
    let info = fs::metadata(path)?;
    Ok((info.len(), info.modified()?))
}

fn replace(target: &Path, new: &Path) -> Result<()> {
    #[cfg(windows)]
    {
        omnivia_platform::fsops::replace(target, new)
            .map_err(|e| Error::Io(std::io::Error::other(e.to_string())))
    }
    #[cfg(not(windows))]
    {
        fs::set_permissions(new, fs::metadata(target)?.permissions())?;
        Ok(fs::rename(new, target)?)
    }
}

/// `changes` : un champ absent reste inchangé, un champ vide est effacé.
pub fn write(path: &Path, changes: &Fields, backups: &Path) -> Result<Written> {
    let kind = kind(path)?;
    let mut changes = changes.clone();
    if let Some(date) = changes.date.as_deref().filter(|d| !d.is_empty()) {
        let date = omnivia_core::date::normalize(date).ok_or(Error::Date)?;
        // L’année seule n’a de sens que dans une étiquette audio.
        if date.len() < 10 && kind != Kind::Audio {
            return Err(Error::Date);
        }
        changes.date = Some(date);
    }
    let mut result = Written::default();
    if writable(kind).is_empty() {
        return Err(Error::Unsupported);
    }
    if kind == Kind::Audio && changes.description.take().is_some() {
        result.warnings.push("description_unsupported");
    }
    if changes == Fields::default() {
        return Err(Error::Unsupported);
    }
    let before = stamp(path)?;
    let temporary = Temporary::beside(path);
    match kind {
        Kind::Audio => audio(path, &temporary.0, &changes)?,
        Kind::Jpeg => {
            let bytes = jpeg(&fs::read(path)?, &changes, &mut result.warnings)?;
            fs::write(&temporary.0, bytes)?;
        }
        _ => {
            let bytes = png_file(&fs::read(path)?, &changes, &mut result.warnings)?;
            fs::write(&temporary.0, bytes)?;
        }
    }
    File::options().write(true).open(&temporary.0)?.sync_all()?;
    verify(&temporary.0, &changes, &result.warnings)?;
    if stamp(path)? != before {
        return Err(Error::Changed);
    }
    fs::create_dir_all(backups)?;
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    result.backup = backups.join(format!("{time}-{name}"));
    fs::copy(path, &result.backup)?;
    replace(path, &temporary.0)?;
    Ok(result)
}

/// La copie doit dire exactement ce qui a été demandé.
fn verify(path: &Path, changes: &Fields, warnings: &[&str]) -> Result<()> {
    let found = crate::read(path)?.fields;
    let audio = kind(path)? == Kind::Audio;
    for (name, wanted, got) in [
        ("titre", &changes.title, &found.title),
        ("auteur", &changes.author, &found.author),
        ("description", &changes.description, &found.description),
        ("commentaire", &changes.comment, &found.comment),
        ("date", &changes.date, &found.date),
    ] {
        let Some(wanted) = wanted else { continue };
        let got = got.as_deref().unwrap_or("");
        let matches = if name == "date" && !wanted.is_empty() {
            // Une date sans heure peut revenir avec une heure nulle.
            got.starts_with(wanted.as_str()) || (audio && wanted.starts_with(got))
        } else {
            got == wanted.trim()
        };
        // Un PNG qui garde son bloc EXIF peut encore annoncer l’ancienne valeur.
        if !matches && !warnings.contains(&"png_exif_kept") {
            return Err(Error::Unsafe(format!("{name} non relu")));
        }
    }
    Ok(())
}

fn png_file(bytes: &[u8], changes: &Fields, warnings: &mut Vec<&'static str>) -> Result<Vec<u8>> {
    let mut chunks = png::parse(bytes)?;
    let packet = xmp::update(png::xmp(&chunks), changes)?;
    png::set_xmp(&mut chunks, &packet)?;
    if chunks.iter().any(|c| &c.kind == b"eXIf") {
        warnings.push("png_exif_kept");
    }
    Ok(png::build(&chunks))
}

fn jpeg(bytes: &[u8], changes: &Fields, warnings: &mut Vec<&'static str>) -> Result<Vec<u8>> {
    let original = Jpeg::parse(bytes)?;
    let exif_bytes = exif(bytes, &original, changes)?;
    let mut image = Jpeg::parse(&exif_bytes)?;
    let packet = xmp::update(image.block(APP1, XMP_ID), changes)?;
    image.set_block(APP1, XMP_ID, packet.as_bytes());
    // IPTC n’a pas de champ « commentaire ».
    if changes.title.is_some()
        || changes.author.is_some()
        || changes.description.is_some()
        || changes.date.is_some()
    {
        let mut truncated = false;
        let block = iptc::update(image.block(APP13, PHOTOSHOP_ID), changes, &mut truncated)?;
        image.set_block(APP13, PHOTOSHOP_ID, &block);
        if truncated {
            warnings.push("truncated");
        }
    }
    // Ni l’image ni les autres blocs ne doivent avoir bougé.
    let ours = |s: &&crate::jpeg::Segment| {
        !(s.marker == APP13 && s.data.starts_with(PHOTOSHOP_ID)
            || s.marker == APP1 && (s.data.starts_with(XMP_ID) || s.data.starts_with(EXIF_ID)))
    };
    if image.tail != original.tail
        || !image
            .segments
            .iter()
            .filter(ours)
            .eq(original.segments.iter().filter(ours))
    {
        return Err(Error::Unsafe("structure de l’image".into()));
    }
    image.build()
}

/// Étiquettes EXIF que la modification a le droit de changer.
fn changed_tags(changes: &Fields) -> Vec<exif::Tag> {
    let mut tags = Vec::new();
    if changes.author.is_some() {
        tags.push(exif::Tag::Artist);
    }
    if changes.description.is_some() {
        tags.push(exif::Tag::ImageDescription);
    }
    if changes.comment.is_some() {
        tags.push(exif::Tag::UserComment);
    }
    if changes.date.is_some() {
        tags.extend([exif::Tag::DateTimeOriginal, exif::Tag::DateTime]);
    }
    tags
}

fn exif(bytes: &[u8], original: &Jpeg, changes: &Fields) -> Result<Vec<u8>> {
    let changed = changed_tags(changes);
    if changed.is_empty() {
        return Ok(bytes.to_vec());
    }
    let text = |value: &str| (!value.is_empty()).then(|| value.as_bytes().to_vec());
    let change = |tag, exif, value| tiff::Change { tag, exif, value };
    let mut wanted = Vec::new();
    if let Some(value) = &changes.author {
        wanted.push(change(tiff::ARTIST, false, text(value)));
    }
    if let Some(value) = &changes.description {
        wanted.push(change(tiff::IMAGE_DESCRIPTION, false, text(value)));
    }
    if let Some(value) = &changes.comment {
        let little = parse_exif(bytes).is_none_or(|e| e.little_endian());
        let comment = (!value.is_empty()).then(|| {
            let mut comment = b"UNICODE\0".to_vec();
            for unit in value.encode_utf16() {
                comment.extend(if little {
                    unit.to_le_bytes()
                } else {
                    unit.to_be_bytes()
                });
            }
            comment
        });
        wanted.push(change(tiff::USER_COMMENT, true, comment));
    }
    if let Some(date) = &changes.date {
        let full = if date.len() == 10 {
            format!("{date} 00:00:00")
        } else {
            date.clone()
        };
        let stamp = text(&full.replacen('-', ":", 2));
        wanted.push(change(tiff::DATE_TIME_ORIGINAL, true, stamp.clone()));
        wanted.push(change(tiff::DATE_TIME, false, stamp));
    }
    let block = tiff::update(original.block(APP1, EXIF_ID), &wanted)?;
    let mut image = Jpeg::parse(bytes)?;
    image.set_block(APP1, EXIF_ID, &block);
    let out = image.build()?;
    preserved(bytes, &out, &changed)?;
    Ok(out)
}

/// Toute information EXIF non demandée doit se retrouver à l’identique.
fn preserved(before: &[u8], after: &[u8], changed: &[exif::Tag]) -> Result<()> {
    let Some(before) = parse_exif(before) else {
        return Ok(());
    };
    let after = parse_exif(after).ok_or_else(|| Error::Unsafe("EXIF illisible".into()))?;
    for field in before.fields() {
        // Positions internes, qui changent forcément.
        let internal = matches!(
            field.tag,
            exif::Tag::ExifIFDPointer
                | exif::Tag::GPSInfoIFDPointer
                | exif::Tag::InteropIFDPointer
                | exif::Tag::JPEGInterchangeFormat
                | exif::Tag::JPEGInterchangeFormatLength
                | exif::Tag::StripOffsets
        );
        if internal || changed.contains(&field.tag) {
            continue;
        }
        let same = after
            .get_field(field.tag, field.ifd_num)
            .is_some_and(|f| f.display_value().to_string() == field.display_value().to_string());
        if !same {
            return Err(Error::Unsafe(format!("EXIF {}", field.tag)));
        }
    }
    Ok(())
}

fn audio(path: &Path, temporary: &Path, changes: &Fields) -> Result<()> {
    fs::copy(path, temporary)?;
    let mut file = lofty::read_from_path(temporary).map_err(|_| Error::Unreadable)?;
    let duration = file.properties().duration();
    let kind = file.primary_tag_type();
    if file.primary_tag().is_none() {
        file.insert_tag(Tag::new(kind));
    }
    let tag = file.primary_tag_mut().ok_or(Error::Unsupported)?;
    if let Some(v) = &changes.title {
        tag.remove_title();
        if !v.is_empty() {
            tag.set_title(v.clone());
        }
    }
    if let Some(v) = &changes.author {
        tag.remove_artist();
        if !v.is_empty() {
            tag.set_artist(v.clone());
        }
    }
    if let Some(v) = &changes.comment {
        tag.remove_comment();
        if !v.is_empty() {
            tag.set_comment(v.clone());
        }
    }
    if let Some(v) = &changes.date {
        tag.remove_date();
        if !v.is_empty() {
            let date = v.replace(' ', "T").parse().map_err(|_| Error::Date)?;
            tag.set_date(date);
        }
    }
    tag.save_to_path(temporary, WriteOptions::default())
        .map_err(|_| Error::Unsupported)?;
    let after = lofty::read_from_path(temporary).map_err(|_| Error::Unreadable)?;
    if after.properties().duration() != duration {
        return Err(Error::Unsafe("durée modifiée".into()));
    }
    Ok(())
}
