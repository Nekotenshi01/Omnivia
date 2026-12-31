//! Ouverture d’un fichier par une application choisie dans Windows, et de la
//! page de Windows qui en décide.

use std::path::Path;

use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::{
    RegGetValueW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ,
};
use windows::Win32::UI::Shell::{
    AssocQueryStringW, SHOpenWithDialog, ShellExecuteW, ASSOCF_NONE, ASSOCSTR_EXECUTABLE,
    OAIF_EXEC, OPENASINFO,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows_core::{w, HSTRING, PCWSTR, PWSTR};

use crate::{wide, Result};

/// L’appelant ne passe que des adresses fixes : jamais un programme.
pub fn with_default(path: &Path) -> Result<()> {
    let name = wide(path);
    launch(PCWSTR(name.as_ptr()))
}

/// Ouvre la fenêtre « Ouvrir avec » de Windows. L’appelant ne passe que des
/// fichiers reconnus comme médias : jamais un programme.
pub fn with_choice(path: &Path) -> Result<()> {
    let name = wide(path);
    // La fenêtre bloque son fil jusqu’au choix : personne ne l’attend.
    std::thread::spawn(move || {
        let info = OPENASINFO {
            pcszFile: PCWSTR(name.as_ptr()),
            pcszClass: PCWSTR::null(),
            oaifInFlags: OAIF_EXEC,
        };
        // SAFETY : COM initialisé et libéré sur ce fil ; `name` vit pendant l’appel.
        unsafe {
            if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() {
                let _ = SHOpenWithDialog(None, &raw const info);
                CoUninitialize();
            }
        }
    });
    Ok(())
}

/// Inscription faite par l’installateur, sous le nom d’Omnivia.
fn is_registered(root: HKEY) -> bool {
    // SAFETY : sans tampon, seule l’existence de la valeur est demandée.
    unsafe {
        RegGetValueW(
            root,
            w!("Software\\RegisteredApplications"),
            w!("Omnivia"),
            RRF_RT_REG_SZ,
            None,
            None,
            None,
        )
    }
    .is_ok()
}

/// Programme que Windows lance pour cette extension (sans point), s’il y en a un.
pub fn handler(extension: &str) -> Option<String> {
    let mut name = [0_u16; 1024];
    let mut size = name.len() as u32;
    // SAFETY : `size` donne la taille de `name` ; les chaînes vivent pendant l’appel.
    unsafe {
        AssocQueryStringW(
            ASSOCF_NONE,
            ASSOCSTR_EXECUTABLE,
            &HSTRING::from(format!(".{extension}")),
            w!("open"),
            Some(PWSTR(name.as_mut_ptr())),
            &raw mut size,
        )
    }
    .ok()
    .ok()?;
    let end = name.iter().position(|&c| c == 0).unwrap_or(name.len());
    Some(String::from_utf16_lossy(&name[..end]))
}

/// Ouvre « Applications par défaut » sur Omnivia, ou la page générale s’il n’est
/// pas inscrit (programme lancé sans installation).
pub fn default_apps() -> Result<()> {
    // Le shell exige un fil COM en appartement.
    std::thread::spawn(|| {
        let page = if is_registered(HKEY_CURRENT_USER) {
            w!("ms-settings:defaultapps?registeredAppUser=Omnivia")
        } else if is_registered(HKEY_LOCAL_MACHINE) {
            w!("ms-settings:defaultapps?registeredAppMachine=Omnivia")
        } else {
            w!("ms-settings:defaultapps")
        };
        // SAFETY : initialisation et libération sur le même fil.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        let result = launch(page);
        // SAFETY : voir ci-dessus.
        unsafe { CoUninitialize() };
        result
    })
    .join()
    .unwrap_or_else(|_| Err(windows_core::Error::from(E_FAIL).into()))
}

/// `target` : chaîne terminée par zéro, vivante pendant l’appel.
fn launch(target: PCWSTR) -> Result<()> {
    // SAFETY : chaînes UTF-16 terminées par zéro, vivantes pendant l’appel.
    let code = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            target,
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
