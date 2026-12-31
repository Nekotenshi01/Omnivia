//! Ouverture à la connexion : la clé `Run` de l’utilisateur, sans élévation. Le
//! Gestionnaire des tâches a le dernier mot : ce qu’il désactive le reste.

use std::path::Path;

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ,
    RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
};
use windows_core::{w, HSTRING, PCWSTR};

use crate::Result;

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const APPROVED: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
/// Présent quand Windows lance Omnivia à la connexion.
pub const ARGUMENT: &str = "--connexion";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Startup {
    Off,
    On,
    /// Demandé dans Omnivia, mais coupé dans le Gestionnaire des tâches.
    Blocked,
}

/// `name` : nom de la valeur, donc de la ligne du Gestionnaire des tâches.
pub fn state(name: &str) -> Startup {
    let name = HSTRING::from(name);
    // SAFETY : sans tampon, seule l’existence de la valeur est demandée.
    let present = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            &name,
            RRF_RT_REG_SZ,
            None,
            None,
            None,
        )
    } == ERROR_SUCCESS;
    if !present {
        return Startup::Off;
    }
    let mut data = [0_u8; 12];
    let mut size = data.len() as u32;
    // SAFETY : `size` donne la taille de `data`, tous deux vivants pendant l’appel.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            APPROVED,
            &name,
            RRF_RT_REG_BINARY,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    // Premier octet impair : désactivé par l’utilisateur.
    if read == ERROR_SUCCESS && data[0] & 1 == 1 {
        Startup::Blocked
    } else {
        Startup::On
    }
}

pub fn set(name: &str, program: Option<&Path>) -> Result<()> {
    let name = HSTRING::from(name);
    let status = if let Some(program) = program {
        let mut line = std::ffi::OsString::from("\"");
        line.push(program);
        line.push(format!("\" {ARGUMENT}"));
        let line = crate::wide(Path::new(&line));
        let size = u32::try_from(line.len() * 2).unwrap_or(0);
        // SAFETY : `line` se termine par zéro et `size` compte ses octets.
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                &name,
                REG_SZ.0,
                Some(line.as_ptr().cast()),
                size,
            )
        }
    } else {
        // SAFETY : chaînes terminées par zéro, vivantes pendant l’appel.
        let removed = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, &name) };
        if removed == ERROR_FILE_NOT_FOUND {
            ERROR_SUCCESS
        } else {
            removed
        }
    };
    Ok(status.ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ajoute_puis_retire() {
        let name = format!("OmniviaEssai{}", std::process::id());
        assert_eq!(state(&name), Startup::Off);
        set(&name, Some(Path::new("C:\\Dossier été\\omnivia.exe"))).expect("ajout");
        assert_eq!(state(&name), Startup::On);
        set(&name, None).expect("retrait");
        assert_eq!(state(&name), Startup::Off);
        set(&name, None).expect("déjà retiré");
    }
}
