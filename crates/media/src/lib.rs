//! Contenu des fichiers : métadonnées (lecture et écriture) et miniatures.

pub mod edit;
mod iptc;
mod jpeg;
mod png;
mod read;
pub mod serve;
mod thumb;
mod tiff;
mod write;
mod xmp;

use serde::Serialize;

pub use read::read;
pub use thumb::{cover, rendition, shrink, thumbnail};
pub use write::{write, Written};

/// Les champs qu’Omnivia sait consulter et modifier. `date` suit la forme de
/// `omnivia_core::date`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Fields {
    pub title: Option<String>,
    pub author: Option<String>,
    pub description: Option<String>,
    pub comment: Option<String>,
    pub date: Option<String>,
}

impl Fields {
    /// Complète les champs absents avec ceux de `other`.
    fn or(&mut self, other: &Self) {
        for (mine, theirs) in [
            (&mut self.title, &other.title),
            (&mut self.author, &other.author),
            (&mut self.description, &other.description),
            (&mut self.comment, &other.comment),
            (&mut self.date, &other.date),
        ] {
            if mine.is_none() {
                mine.clone_from(theirs);
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Tag {
    /// `exif`, `iptc`, `xmp` ou `audio`.
    pub group: &'static str,
    pub name: String,
    pub value: String,
}

#[derive(Debug, Default, Serialize)]
pub struct FileMetadata {
    /// Ce que le fichier contient réellement.
    pub fields: Fields,
    pub tags: Vec<Tag>,
    /// Champs qui peuvent être écrits dans ce fichier.
    pub writable: Vec<&'static str>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("lecture ou écriture impossible : {0}")]
    Io(#[from] std::io::Error),
    #[error("ce format ne permet pas d’écrire ces informations")]
    Unsupported,
    #[error("le fichier est abîmé ou dans une forme non prise en charge")]
    Unreadable,
    #[error("la modification aurait abîmé d’autres informations : {0}")]
    Unsafe(String),
    #[error("le fichier a changé pendant l’opération")]
    Changed,
    #[error("date incomplète ou invalide")]
    Date,
}

impl Error {
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Io(_) => "file_io",
            Self::Unsupported => "unsupported",
            Self::Unreadable => "unreadable",
            Self::Unsafe(_) => "unsafe_write",
            Self::Changed => "changed",
            Self::Date => "bad_date",
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

const MAX_TEXT: usize = 4000;

/// Texte sans caractères parasites, borné ; `None` s’il est vide.
fn clean(text: &str) -> Option<String> {
    let text: String = text
        .trim_matches(['\0', ' ', '\r', '\n'])
        .chars()
        .take(MAX_TEXT)
        .collect();
    (!text.is_empty()).then_some(text)
}

/// La photo dit-elle où elle a été prise (EXIF GPS) ?
#[must_use]
pub fn has_location(path: &std::path::Path) -> bool {
    std::fs::File::open(path)
        .ok()
        .and_then(|file| {
            exif::Reader::new()
                .read_from_container(&mut std::io::BufReader::new(file))
                .ok()
        })
        .is_some_and(|data| {
            data.get_field(exif::Tag::GPSLatitude, exif::In::PRIMARY)
                .is_some()
        })
}
