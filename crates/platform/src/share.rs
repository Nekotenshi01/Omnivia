//! Feuille de partage de Windows depuis une application de bureau.

use std::path::Path;

use windows::ApplicationModel::DataTransfer::{DataRequestedEventArgs, DataTransferManager};
use windows::Foundation::TypedEventHandler;
use windows::Storage::{IStorageItem, StorageFile};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::IDataTransferManagerInterop;
use windows_collections::IIterable;
use windows_core::{factory, AgileReference, Interface, HSTRING};

use crate::{Error, Result};

/// Prépare le fichier à partager. À appeler hors du fil d’interface.
pub fn storage_item(path: &Path) -> Result<AgileReference<IStorageItem>> {
    if !path.is_file() {
        return Err(Error::NotFound);
    }
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.get()?;
    let item: IStorageItem = file.cast()?;
    // Référence « agile » : utilisable depuis un autre fil.
    Ok(AgileReference::new(&item)?)
}

/// Ouvre la feuille de partage. À appeler sur le fil de la fenêtre `hwnd`.
///
/// Le gestionnaire précédent doit être retiré avec le jeton retourné.
pub fn show(
    hwnd: isize,
    files: Vec<AgileReference<IStorageItem>>,
    previous: Option<i64>,
) -> Result<i64> {
    let hwnd = HWND(hwnd as *mut _);
    let interop = factory::<DataTransferManager, IDataTransferManagerInterop>()?;
    // SAFETY : `hwnd` désigne une fenêtre vivante du fil appelant.
    let manager: DataTransferManager = unsafe { interop.GetForWindow(hwnd)? };
    if let Some(token) = previous {
        manager.RemoveDataRequested(token)?;
    }
    let handler =
        TypedEventHandler::<DataTransferManager, DataRequestedEventArgs>::new(move |_, args| {
            if let Some(args) = args.as_ref() {
                let data = args.Request()?.Data()?;
                data.Properties()?
                    .SetTitle(&HSTRING::from("Partage Omnivia"))?;
                let mut resolved = Vec::with_capacity(files.len());
                for file in &files {
                    resolved.push(Some(file.resolve()?));
                }
                let items: IIterable<IStorageItem> = resolved.into();
                data.SetStorageItemsReadOnly(&items)?;
            }
            Ok(())
        });
    let token = manager.DataRequested(&handler)?;
    // SAFETY : même fenêtre que ci-dessus.
    unsafe { interop.ShowShareUIForWindow(hwnd)? };
    Ok(token)
}
