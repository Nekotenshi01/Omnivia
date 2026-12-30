//! Impression par le verbe « print » du shell (assistant de Windows pour les images).

use std::path::Path;

use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows_core::{w, PCWSTR};

use crate::{wide, Error, Result};

const IMAGE_EXTENSIONS: [&str; 7] = ["jpg", "jpeg", "png", "bmp", "gif", "tif", "tiff"];

/// Limité aux images : le verbe « print » d’un autre type de fichier lancerait
/// un programme non maîtrisé (SEC-02).
pub fn print_image(path: &Path) -> Result<()> {
    let is_image = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| IMAGE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()));
    if !path.is_file() || !is_image {
        return Err(Error::NotFound);
    }
    let name = wide(path);
    // SAFETY : chaînes terminées par zéro, vivantes pendant l’appel.
    let code = unsafe {
        ShellExecuteW(
            None,
            w!("print"),
            PCWSTR(name.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    // ShellExecute signale un échec par une valeur inférieure ou égale à 32.
    if code.0 as isize <= 32 {
        return Err(Error::Windows(windows_core::Error::from_win32()));
    }
    Ok(())
}
