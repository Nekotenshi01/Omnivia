//! Ouverture d’un fichier par l’application que Windows lui associe.

use std::path::Path;

use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows_core::{w, PCWSTR};

use crate::{wide, Result};

/// L’appelant ne passe que des fichiers reconnus comme médias : jamais un programme.
pub fn with_default(path: &Path) -> Result<()> {
    let name = wide(path);
    // SAFETY : chaînes UTF-16 terminées par zéro, vivantes pendant l’appel.
    let code = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(name.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // Convention ancienne : au-delà de 32, c’est réussi.
    if code.0 as usize > 32 {
        Ok(())
    } else {
        Err(windows_core::Error::from_win32().into())
    }
}
