//! Envoi d’un fichier à l’interface : type annoncé, mode d’affichage et lecture
//! par tranches (indispensable pour avancer dans une vidéo).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::Result;

/// Taille d’une tranche : la vidéo n’est jamais chargée en entier en mémoire.
const CHUNK: u64 = 2 * 1024 * 1024;
/// Au-delà, un fichier demandé sans tranche n’est envoyé que par morceaux.
const WHOLE: u64 = 256 * 1024 * 1024;

fn extension(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

/// Type que la WebView sait peut-être afficher ; `None` : il faut une image
/// convertie (TIFF, HEIC, RAW).
#[must_use]
pub fn mime(path: &Path) -> Option<&'static str> {
    Some(match extension(path).as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "svg" => "image/svg+xml",
        // Le codec contenu dans le fichier décide ensuite de la lecture.
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "avi" => "video/x-msvideo",
        "wmv" => "video/x-ms-wmv",
        "mpg" | "mpeg" => "video/mpeg",
        "3gp" => "video/3gpp",
        "mts" | "m2ts" => "video/mp2t",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "flac" => "audio/flac",
        "wav" => "audio/wav",
        "ogg" | "opus" => "audio/ogg",
        _ => return None,
    })
}

#[derive(Debug)]
pub struct Part {
    pub bytes: Vec<u8>,
    /// Début, fin incluse et taille totale si la réponse est partielle.
    pub range: Option<(u64, u64, u64)>,
}

/// « bytes=a-b », « bytes=a- » ou « bytes=-n », bornés à la taille du fichier.
fn bounds(header: &str, size: u64) -> Option<(u64, u64)> {
    let spec = header.strip_prefix("bytes=")?.split(',').next()?.trim();
    let (from, to) = spec.split_once('-')?;
    let last = size.checked_sub(1)?;
    let (start, end) = if from.is_empty() {
        (size.saturating_sub(to.parse().ok()?), last)
    } else {
        let end = if to.is_empty() {
            last
        } else {
            to.parse::<u64>().ok()?.min(last)
        };
        (from.parse().ok()?, end)
    };
    (start <= end).then_some((start, end))
}

/// `range` est l’en-tête de la demande. `None` : tranche impossible (416).
pub fn part(path: &Path, range: Option<&str>) -> Result<Option<Part>> {
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    let wanted = match range {
        Some(header) => match bounds(header, size) {
            Some(found) => Some(found),
            None => return Ok(None),
        },
        None => (size > WHOLE).then(|| (0, size - 1)),
    };
    let Some((start, end)) = wanted else {
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        return Ok(Some(Part { bytes, range: None }));
    };
    let end = end.min(start + CHUNK - 1);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(end - start + 1).read_to_end(&mut bytes)?;
    let end = start + (bytes.len() as u64).saturating_sub(1);
    Ok(Some(Part {
        bytes,
        range: Some((start, end, size)),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tranches_demandees_par_une_video() {
        assert_eq!(bounds("bytes=0-", 100), Some((0, 99)));
        assert_eq!(bounds("bytes=10-19", 100), Some((10, 19)));
        assert_eq!(bounds("bytes=90-500", 100), Some((90, 99)));
        assert_eq!(bounds("bytes=-5", 100), Some((95, 99)));
        assert_eq!(bounds("bytes=100-", 100), None);
        assert_eq!(bounds("bytes=0-", 0), None);
        assert_eq!(bounds("octets", 100), None);
    }

    #[test]
    fn grand_fichier_servi_par_morceaux() {
        let path = std::env::temp_dir().join(format!("omnivia-serve-{}", std::process::id()));
        std::fs::write(&path, vec![7_u8; 3 * 1024 * 1024]).expect("fichier");
        let first = part(&path, Some("bytes=0-"))
            .expect("lecture")
            .expect("part");
        assert_eq!(first.bytes.len() as u64, CHUNK);
        assert_eq!(first.range, Some((0, CHUNK - 1, 3 * 1024 * 1024)));
        let whole = part(&path, None).expect("lecture").expect("part");
        assert_eq!((whole.bytes.len(), whole.range), (3 * 1024 * 1024, None));
        std::fs::remove_file(path).expect("nettoyage");
    }
}
