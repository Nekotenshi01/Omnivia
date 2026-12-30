//! Identité des fichiers et priorité du travail de fond.

use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT,
};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN,
};

/// Numéro de volume et index du fichier : stable après renommage ou déplacement
/// sur le même volume. Aucun droit de lecture du contenu n’est demandé.
#[must_use]
pub fn file_identity(path: &Path) -> Option<Vec<u8>> {
    let file = OpenOptions::new()
        .access_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)
        .ok()?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY : le descripteur reste ouvert pendant l’appel et `info` est valide.
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info) }.ok()?;
    let mut identity = Vec::with_capacity(12);
    identity.extend(info.dwVolumeSerialNumber.to_le_bytes());
    identity.extend(info.nFileIndexHigh.to_le_bytes());
    identity.extend(info.nFileIndexLow.to_le_bytes());
    Some(identity)
}

/// Le fil courant cède le processeur et le disque aux autres programmes.
pub fn lower_thread_priority() {
    // SAFETY : pseudo-descripteur du fil courant ; l’échec est sans conséquence.
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
}
