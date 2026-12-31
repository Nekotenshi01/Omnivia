//! Seul module qui appelle les API Windows (ARC-07).

#![cfg(windows)]

pub mod audio;
pub mod fsinfo;
pub mod fsops;
pub mod open;
pub mod outbox;
pub mod print;
pub mod recycle;
pub mod share;
pub mod startup;
pub mod thumbs;

use std::os::windows::ffi::OsStrExt;
use std::path::Path;

/// Erreur d’un appel à Windows, avec un message destiné à l’utilisateur.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Corbeille indisponible pour ce fichier : {0}. Rien n’a été supprimé.")]
    NoRecycleBin(&'static str),
    #[error("Fichier introuvable.")]
    NotFound,
    #[error("Windows a refusé l’opération : {0}")]
    Windows(#[from] windows_core::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Message de Windows, quand la fenêtre d’Omnivia ne peut pas s’ouvrir.
pub fn alert(title: &str, text: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    // SAFETY : chaînes vivantes pendant l’appel, aucune fenêtre parente.
    unsafe {
        MessageBoxW(
            None,
            &windows_core::HSTRING::from(text),
            &windows_core::HSTRING::from(title),
            MB_OK | MB_ICONERROR,
        );
    }
}

/// Chaîne UTF-16 terminée par un zéro, sans perte pour les noms Windows.
pub(crate) fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}
