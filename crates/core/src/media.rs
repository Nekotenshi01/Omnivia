//! Types de média reconnus, d’après l’extension.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Media {
    Image,
    Video,
    Audio,
}

// « ts » est absent : ce serait aussi l’extension de fichiers de code (TypeScript).
const IMAGES: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "bmp", "webp", "tif", "tiff", "heic", "heif", "avif", "cr2",
    "cr3", "nef", "arw", "dng", "orf", "rw2", "raf", "svg",
];
const VIDEOS: &[&str] = &[
    "mp4", "m4v", "mov", "avi", "mkv", "wmv", "webm", "mpg", "mpeg", "3gp", "mts", "m2ts",
];
const AUDIOS: &[&str] = &[
    "mp3", "flac", "m4a", "aac", "ogg", "opus", "wav", "wma", "aif", "aiff",
];

impl Media {
    /// `extension` sans point et en minuscules.
    #[must_use]
    pub fn from_extension(extension: &str) -> Option<Self> {
        [
            (IMAGES, Self::Image),
            (VIDEOS, Self::Video),
            (AUDIOS, Self::Audio),
        ]
        .into_iter()
        .find_map(|(list, media)| list.contains(&extension).then_some(media))
    }

    /// Extensions reconnues, sans point et en minuscules.
    #[must_use]
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Image => IMAGES,
            Self::Video => VIDEOS,
            Self::Audio => AUDIOS,
        }
    }

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Video => "video",
            Self::Audio => "audio",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Self {
        match value {
            "video" => Self::Video,
            "audio" => Self::Audio,
            _ => Self::Image,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_reconnues() {
        assert_eq!(Media::from_extension("jpg"), Some(Media::Image));
        assert_eq!(Media::from_extension("mkv"), Some(Media::Video));
        assert_eq!(Media::from_extension("flac"), Some(Media::Audio));
        assert_eq!(Media::from_extension("ts"), None);
        assert_eq!(Media::from_extension("docx"), None);
    }

    #[test]
    fn installateur_propose_les_memes_extensions() {
        let script = include_str!("../../../packaging/windows/omnivia.iss");
        for (name, list) in [("Images", IMAGES), ("Videos", VIDEOS), ("Audios", AUDIOS)] {
            let line = format!("#define {name} \"{}\"", list.join(" "));
            assert!(script.lines().any(|l| l == line), "attendu : {line}");
        }
    }
}
