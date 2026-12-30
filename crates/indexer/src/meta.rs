//! Métadonnées lues dans les fichiers. La position géographique n’est pas copiée.
//! Un fichier illisible par ces bibliothèques reste indexé, sans métadonnées.

use std::fs::File;
use std::io::BufReader;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

use lofty::file::{AudioFile, TaggedFileExt};
use lofty::tag::Accessor;
use omnivia_core::media::Media;
use omnivia_store::Metadata;
use serde_json::{Map, Value};

/// Longueur maximale d’une valeur de texte conservée.
const MAX_TEXT: usize = 500;

pub fn read(path: &Path, media: Media) -> Metadata {
    // Un fichier piégé ne doit pas arrêter l’analyse.
    catch_unwind(AssertUnwindSafe(|| match media {
        Media::Image => image(path),
        Media::Audio | Media::Video => audio_video(path, media),
    }))
    .unwrap_or_default()
}

fn text(details: &mut Map<String, Value>, key: &str, value: Option<impl AsRef<str>>) {
    if let Some(value) = value {
        let value: String = value
            .as_ref()
            .trim_matches(['"', ' ', '\0'])
            .chars()
            .take(MAX_TEXT)
            .collect();
        if !value.is_empty() {
            details.insert(key.into(), Value::String(value));
        }
    }
}

fn finish(mut metadata: Metadata, details: Map<String, Value>) -> Metadata {
    if !details.is_empty() {
        metadata.details = Some(Value::Object(details).to_string());
    }
    metadata
}

fn image(path: &Path) -> Metadata {
    let mut metadata = Metadata::default();
    let mut details = Map::new();
    if let Ok(size) = imagesize::size(path) {
        metadata.width = u32::try_from(size.width).ok();
        metadata.height = u32::try_from(size.height).ok();
    }
    let exif = File::open(path).ok().and_then(|file| {
        exif::Reader::new()
            .read_from_container(&mut BufReader::new(file))
            .ok()
    });
    if let Some(exif) = exif {
        let field = |tag| exif.get_field(tag, exif::In::PRIMARY);
        let ascii = |tag| field(tag).map(|f| f.display_value().to_string());
        metadata.orientation = field(exif::Tag::Orientation)
            .and_then(|f| f.value.get_uint(0))
            .and_then(|v| u16::try_from(v).ok());
        // Forme « AAAA-MM-JJ hh:mm:ss », sans fuseau : heure locale de l’appareil.
        metadata.embedded_date =
            ascii(exif::Tag::DateTimeOriginal).or_else(|| ascii(exif::Tag::DateTime));
        text(&mut details, "make", ascii(exif::Tag::Make));
        text(&mut details, "model", ascii(exif::Tag::Model));
    }
    finish(metadata, details)
}

fn audio_video(path: &Path, media: Media) -> Metadata {
    let mut metadata = Metadata::default();
    let mut details = Map::new();
    if let Ok(file) = lofty::read_from_path(path) {
        let duration = file.properties().duration().as_millis();
        metadata.duration_ms = i64::try_from(duration).ok().filter(|ms| *ms > 0);
        if let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) {
            text(&mut details, "title", tag.title());
            text(&mut details, "artist", tag.artist());
            text(&mut details, "album", tag.album());
            text(&mut details, "genre", tag.genre());
            if let Some(track) = tag.track() {
                details.insert("track".into(), track.into());
            }
            if media == Media::Audio {
                metadata.embedded_date = tag.date().map(|d| d.to_string());
            }
        }
    }
    finish(metadata, details)
}
