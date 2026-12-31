//! Envoi vers d’autres programmes : LocalSend, navigateur et Explorateur.
//! Omnivia leur confie les fichiers ; il ne sait pas si l’envoi a abouti.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::{
    RegGetValueW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ,
};
use windows::Win32::UI::Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems};
use windows_core::{w, PCWSTR};

use crate::{wide, Error, Result};

/// Clé d’installation écrite par le programme d’installation de LocalSend.
const LOCALSEND_KEY: PCWSTR = w!(
    "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{00809252-FEC6-448E-83B4-E7F55AE7E47D}_is1"
);

fn registered(root: HKEY) -> Option<PathBuf> {
    let mut buffer = [0u16; 1024];
    let mut size = size_of_val(&buffer) as u32;
    // SAFETY : tampon et taille cohérents.
    let status = unsafe {
        RegGetValueW(
            root,
            LOCALSEND_KEY,
            w!("InstallLocation"),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    status.ok().ok()?;
    let end = buffer.iter().position(|c| *c == 0)?;
    Some(PathBuf::from(String::from_utf16_lossy(&buffer[..end])))
}

/// Programme LocalSend installé. La version du Microsoft Store n’a pas de
/// chemin utilisable : elle passe par le partage de Windows.
#[must_use]
pub fn localsend() -> Option<PathBuf> {
    let folder = |variable: &str, rest: &str| {
        std::env::var_os(variable).map(|base| Path::new(&base).join(rest))
    };
    [
        registered(HKEY_CURRENT_USER),
        registered(HKEY_LOCAL_MACHINE),
        folder("ProgramFiles", "LocalSend"),
        folder("LOCALAPPDATA", "Programs\\LocalSend"),
    ]
    .into_iter()
    .flatten()
    .map(|dir| dir.join("localsend_app.exe"))
    .find(|exe| exe.is_file())
}

/// Ouvre l’Explorateur avec les fichiers sélectionnés, une fenêtre par dossier.
pub fn reveal(paths: &[PathBuf]) -> Result<()> {
    let mut folders: BTreeMap<PathBuf, Vec<Vec<u16>>> = BTreeMap::new();
    for path in paths {
        let parent = path.parent().ok_or(Error::NotFound)?;
        folders
            .entry(parent.to_path_buf())
            .or_default()
            .push(wide(path));
    }
    // Le shell exige un fil COM en appartement.
    std::thread::spawn(move || {
        // SAFETY : initialisation et libération sur le même fil ; chaque
        // identifiant créé est libéré.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let mut result = Ok(());
            for (folder, files) in folders {
                let folder = wide(&folder);
                let parent = ILCreateFromPathW(PCWSTR(folder.as_ptr()));
                let items: Vec<_> = files
                    .iter()
                    .map(|f| ILCreateFromPathW(PCWSTR(f.as_ptr())).cast_const())
                    .collect();
                if parent.is_null() {
                    result = Err(Error::NotFound);
                } else if let Err(error) = SHOpenFolderAndSelectItems(parent, Some(&items), 0) {
                    result = Err(error.into());
                }
                for item in items {
                    ILFree(Some(item));
                }
                ILFree(Some(parent));
            }
            CoUninitialize();
            result
        }
    })
    .join()
    .unwrap_or_else(|_| Err(Error::Windows(E_FAIL.into())))
}
