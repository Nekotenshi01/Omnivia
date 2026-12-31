//! Application des exclusions. Tout ce qui est exclu est ignoré : ni affiché,
//! ni indexé, ni compté.

use std::collections::HashSet;

use crate::exclusion::ExclusionKind;
use crate::location::{is_within, path_key};

#[derive(Debug, Default, Clone)]
pub struct Matcher {
    folders: Vec<String>,
    files: HashSet<String>,
    names: Vec<Vec<char>>,
    extensions: HashSet<String>,
    windows: bool,
}

impl Matcher {
    #[must_use]
    pub fn new<'a>(
        rules: impl IntoIterator<Item = (ExclusionKind, &'a str)>,
        windows: bool,
    ) -> Self {
        let mut matcher = Self {
            windows,
            ..Self::default()
        };
        for (kind, value) in rules {
            match kind {
                ExclusionKind::Folder => matcher.folders.push(path_key(value, windows)),
                ExclusionKind::File => {
                    matcher.files.insert(path_key(value, windows));
                }
                ExclusionKind::Name => matcher.names.push(value.to_lowercase().chars().collect()),
                ExclusionKind::Extension => {
                    matcher.extensions.insert(value.to_lowercase());
                }
            }
        }
        matcher
    }

    /// Des fichiers précis sont exclus.
    #[must_use]
    pub fn has_files(&self) -> bool {
        !self.files.is_empty()
    }

    /// Le dossier ou le fichier est exclu, ou se trouve dans un dossier exclu.
    #[must_use]
    pub fn excludes_path(&self, path: &str) -> bool {
        if self.folders.is_empty() && self.files.is_empty() {
            return false;
        }
        let key = path_key(path, self.windows);
        self.files.contains(&key)
            || self
                .folders
                .iter()
                .any(|folder| key == *folder || is_within(&key, folder))
    }

    /// Le nom (d’un fichier ou d’un dossier) correspond à un motif.
    #[must_use]
    pub fn excludes_name(&self, name: &str) -> bool {
        if self.names.is_empty() {
            return false;
        }
        let name: Vec<char> = name.to_lowercase().chars().collect();
        self.names.iter().any(|pattern| wildcard(pattern, &name))
    }

    /// `extension` sans point.
    #[must_use]
    pub fn excludes_extension(&self, extension: &str) -> bool {
        self.extensions.contains(&extension.to_lowercase())
    }
}

/// Ce qu’il faut savoir d’une exclusion de dossier face aux autres règles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Note {
    /// Déjà couverte par une exclusion d’un dossier parent.
    Covered,
    /// Exclut un emplacement entier.
    HidesLocation,
    /// En dehors de tous les emplacements : sans effet pour l’instant.
    Outside,
}

/// Clés produites par [`path_key`].
#[must_use]
pub fn folder_note(folder: &str, exclusions: &[String], roots: &[String]) -> Option<Note> {
    let within = |a: &str, b: &str| a == b || is_within(a, b);
    if exclusions.iter().any(|other| is_within(folder, other)) {
        Some(Note::Covered)
    } else if roots.iter().any(|root| within(root, folder)) {
        Some(Note::HidesLocation)
    } else if !roots.iter().any(|root| within(folder, root)) {
        Some(Note::Outside)
    } else {
        None
    }
}

/// `*` : suite quelconque, `?` : un caractère. Sans retour arrière exponentiel.
fn wildcard(pattern: &[char], text: &[char]) -> bool {
    let (mut p, mut t) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while t < text.len() {
        if p < pattern.len() && pattern[p] == '*' {
            star = Some((p, t));
            p += 1;
        } else if p < pattern.len() && (pattern[p] == '?' || pattern[p] == text[t]) {
            p += 1;
            t += 1;
        } else if let Some((sp, st)) = star {
            p = sp + 1;
            t = st + 1;
            star = Some((sp, st + 1));
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|c| *c == '*')
}

#[cfg(test)]
mod tests {
    use super::*;
    use ExclusionKind::{Extension, Folder, Name};

    #[test]
    fn dossier_exclu_et_tout_son_contenu() {
        let m = Matcher::new([(Folder, r"C:\Image\Preuve")], true);
        assert!(m.excludes_path(r"c:/image/PREUVE"));
        assert!(m.excludes_path(r"C:\Image\Preuve\2025\a.jpg"));
        assert!(!m.excludes_path(r"C:\Image\Preuves"));
        assert!(!m.excludes_path(r"C:\Image"));
    }

    #[test]
    fn fichier_exclu_seul() {
        let m = Matcher::new([(ExclusionKind::File, r"C:\Image\a.jpg")], true);
        assert!(m.excludes_path(r"c:/image/A.JPG"));
        assert!(!m.excludes_path(r"C:\Image\a.jpg.png") && !m.excludes_path(r"C:\Image"));
    }

    #[test]
    fn exclusions_imbriquees() {
        let m = Matcher::new([(Folder, r"C:\A"), (Folder, r"C:\A\B")], true);
        assert!(m.excludes_path(r"C:\A\B\c"));
        assert!(m.excludes_path(r"C:\A\x"));
    }

    #[test]
    fn motifs_et_extensions() {
        let m = Matcher::new(
            [(Name, "cache*"), (Name, "IMG_????.jpg"), (Extension, "tmp")],
            true,
        );
        assert!(m.excludes_name("Cache des vignettes"));
        assert!(m.excludes_name("img_0001.JPG"));
        assert!(!m.excludes_name("img_01.jpg"));
        assert!(m.excludes_extension("TMP"));
        assert!(!m.excludes_extension("jpg"));
    }

    #[test]
    fn conflits_de_chemins_signales() {
        let key = |p: &str| path_key(p, true);
        let roots = [key(r"C:\Image")];
        let all = [key(r"C:\Image\A"), key(r"C:\Image\A\B"), key(r"C:\")];
        let note = |p: &str, others: &[String]| folder_note(&key(p), others, &roots);
        assert_eq!(note(r"C:\Image\A\B", &all[..2]), Some(Note::Covered));
        assert_eq!(note(r"C:\Image\A", &all[..2]), None);
        assert_eq!(note(r"C:\Image", &[]), Some(Note::HidesLocation));
        assert_eq!(note(r"D:\Autre", &[]), Some(Note::Outside));
    }

    #[test]
    fn jokers_difficiles() {
        let w = |p: &str, t: &str| {
            wildcard(
                &p.chars().collect::<Vec<_>>(),
                &t.chars().collect::<Vec<_>>(),
            )
        };
        assert!(w("*a*b", "xxaxxab"));
        assert!(!w("*a*b", "xxbxxa"));
        assert!(w("a*", "a"));
    }
}
