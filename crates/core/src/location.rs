//! Comparaison d’emplacements : empêcher d’indexer deux fois le même dossier.

/// Clé de comparaison d’un chemin absolu. Sous Windows, la casse et le sens
/// des barres ne distinguent pas deux dossiers.
#[must_use]
pub fn path_key(path: &str, windows: bool) -> String {
    let mut key = if windows {
        path.replace('/', "\\").to_lowercase()
    } else {
        path.to_owned()
    };
    let separator = if windows { '\\' } else { '/' };
    while key.len() > 1 && key.ends_with(separator) {
        key.pop();
    }
    key
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlap {
    Same,
    /// Le nouveau dossier est à l’intérieur de l’existant.
    Inside,
    /// Le nouveau dossier contient l’existant.
    Contains,
}

/// `child` est strictement à l’intérieur de `parent` (clés de [`path_key`]).
#[must_use]
pub fn is_within(child: &str, parent: &str) -> bool {
    child
        .strip_prefix(parent)
        .is_some_and(|rest| parent.ends_with(['\\', '/']) || rest.starts_with(['\\', '/']))
}

/// Recouvrement entre deux clés produites par [`path_key`].
#[must_use]
pub fn overlap(new: &str, existing: &str) -> Option<Overlap> {
    if new == existing {
        Some(Overlap::Same)
    } else if is_within(new, existing) {
        Some(Overlap::Inside)
    } else if is_within(existing, new) {
        Some(Overlap::Contains)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(a: &str, b: &str) -> Option<Overlap> {
        overlap(&path_key(a, true), &path_key(b, true))
    }

    #[test]
    fn meme_dossier_malgre_casse_et_barres() {
        assert_eq!(win("C:/Photos/", "c:\\PHOTOS"), Some(Overlap::Same));
    }

    #[test]
    fn imbrication_dans_les_deux_sens() {
        assert_eq!(win("C:\\Photos\\2024", "C:\\Photos"), Some(Overlap::Inside));
        assert_eq!(
            win("C:\\Photos", "C:\\Photos\\2024"),
            Some(Overlap::Contains)
        );
        assert_eq!(win("D:\\Photos", "D:\\"), Some(Overlap::Inside));
    }

    #[test]
    fn prefixe_de_nom_sans_recouvrement() {
        assert_eq!(win("C:\\Photos2", "C:\\Photos"), None);
    }

    #[test]
    fn casse_distincte_hors_windows() {
        assert_eq!(
            overlap(&path_key("/a/B", false), &path_key("/a/b", false)),
            None
        );
    }
}
