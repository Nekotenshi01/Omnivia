//! Validation des règles d’exclusion saisies par l’utilisateur.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExclusionKind {
    Folder,
    /// Un fichier précis, retiré d’Omnivia.
    File,
    Name,
    Extension,
}

impl ExclusionKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Folder => "folder",
            Self::File => "file",
            Self::Name => "name",
            Self::Extension => "extension",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "folder" => Some(Self::Folder),
            "file" => Some(Self::File),
            "name" => Some(Self::Name),
            "extension" => Some(Self::Extension),
            _ => None,
        }
    }
}

const MAX_NAME: usize = 255;
const MAX_EXTENSION: usize = 16;

/// Normalise un motif de nom ou une extension ; `None` si la saisie est invalide.
/// Dossiers et fichiers sont désignés par leur chemin et ne passent pas par ici.
#[must_use]
pub fn normalize(kind: ExclusionKind, value: &str) -> Option<String> {
    let value = value.trim();
    match kind {
        ExclusionKind::Folder | ExclusionKind::File => None,
        ExclusionKind::Name => {
            let valid = !value.is_empty()
                && value.chars().count() <= MAX_NAME
                && !value.contains(['\\', '/', ':', '"', '<', '>', '|'])
                && !value.chars().any(char::is_control)
                // « * » seul exclurait tout.
                && value.chars().any(|c| !matches!(c, '*' | '?' | '.'));
            valid.then(|| value.to_owned())
        }
        ExclusionKind::Extension => {
            let ext = value
                .strip_prefix('.')
                .unwrap_or(value)
                .to_ascii_lowercase();
            let valid = !ext.is_empty()
                && ext.len() <= MAX_EXTENSION
                && ext.chars().all(|c| c.is_ascii_alphanumeric());
            valid.then_some(ext)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_normalisee() {
        assert_eq!(
            normalize(ExclusionKind::Extension, " .TMP "),
            Some("tmp".into())
        );
        assert_eq!(normalize(ExclusionKind::Extension, "a b"), None);
        assert_eq!(normalize(ExclusionKind::Extension, ""), None);
    }

    #[test]
    fn motif_de_nom() {
        assert_eq!(
            normalize(ExclusionKind::Name, "cache*"),
            Some("cache*".into())
        );
        assert_eq!(normalize(ExclusionKind::Name, "*"), None);
        assert_eq!(normalize(ExclusionKind::Name, "a\\b"), None);
    }
}
