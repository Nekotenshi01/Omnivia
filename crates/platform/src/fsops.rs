//! Remplacement et renommage de fichiers sans perte.

use std::path::Path;

use windows::Win32::Foundation::ERROR_NOT_SAME_DEVICE;
use windows::Win32::Storage::FileSystem::{
    MoveFileExW, ReplaceFileW, MOVEFILE_WRITE_THROUGH, REPLACEFILE_WRITE_THROUGH,
};
use windows_core::PCWSTR;

use crate::{wide, Result};

/// Met `new` à la place de `target` en conservant la date de création et les droits.
pub fn replace(target: &Path, new: &Path) -> Result<()> {
    let (target, new) = (wide(target), wide(new));
    // SAFETY : chaînes UTF-16 terminées par zéro, vivantes pendant l’appel.
    unsafe {
        ReplaceFileW(
            PCWSTR(target.as_ptr()),
            PCWSTR(new.as_ptr()),
            PCWSTR::null(),
            REPLACEFILE_WRITE_THROUGH,
            None,
            None,
        )
    }?;
    Ok(())
}

/// Le renommage a échoué parce que la destination est sur un autre volume.
#[must_use]
pub fn other_disk(error: &windows_core::Error) -> bool {
    error.code() == ERROR_NOT_SAME_DEVICE.to_hresult()
}

/// Renomme sans jamais écraser un fichier existant.
pub fn rename_new(from: &Path, to: &Path) -> Result<()> {
    let (from, to) = (wide(from), wide(to));
    // SAFETY : chaînes UTF-16 terminées par zéro, vivantes pendant l’appel.
    unsafe {
        MoveFileExW(
            PCWSTR(from.as_ptr()),
            PCWSTR(to.as_ptr()),
            MOVEFILE_WRITE_THROUGH,
        )
    }?;
    Ok(())
}
