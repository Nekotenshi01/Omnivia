//! Envoi à la Corbeille, sans jamais supprimer définitivement (REL-03, SEC-12).
//!
//! Deux protections : un contrôle préalable du volume, puis un contrôle par le
//! shell juste avant la suppression, qui annule si Windows ne prévoit pas la
//! Corbeille (corbeille désactivée, fichier trop gros).

use std::path::{Component, Path, Prefix};

use windows::Win32::Foundation::E_ABORT;
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{
    FileOperation, IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl,
    IShellItem, SHCreateItemFromParsingName, SHQueryRecycleBinW, FOFX_EARLYFAILURE,
    FOFX_RECYCLEONDELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
    SHQUERYRBINFO, TSF_DELETE_RECYCLE_IF_POSSIBLE,
};
use windows_core::{implement, Ref, HRESULT, PCWSTR};

use crate::{wide, Error, Result};

const DRIVE_FIXED: u32 = 3;

/// Vérifie que le volume du fichier possède une Corbeille. Le chemin doit être absolu.
pub fn check_recyclable(path: &Path) -> Result<()> {
    if !path.exists() {
        return Err(Error::NotFound);
    }
    let root = match path.components().next() {
        Some(Component::Prefix(p)) => match p.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
                format!("{}:\\", char::from(letter))
            }
            _ => return Err(Error::NoRecycleBin("emplacement réseau")),
        },
        _ => return Err(Error::NoRecycleBin("chemin non absolu")),
    };
    let root = wide(Path::new(&root));
    // SAFETY : `root` est une chaîne UTF-16 terminée par zéro, vivante pendant les appels.
    let drive = unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) };
    if drive != DRIVE_FIXED {
        return Err(Error::NoRecycleBin("disque réseau ou amovible"));
    }
    let mut info = SHQUERYRBINFO {
        cbSize: size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    // SAFETY : `info` a la taille annoncée dans `cbSize`.
    unsafe { SHQueryRecycleBinW(PCWSTR(root.as_ptr()), &mut info) }
        .map_err(|_| Error::NoRecycleBin("aucune Corbeille sur ce volume"))
}

/// Envoie un fichier ou un dossier à la Corbeille.
pub fn recycle(path: &Path) -> Result<()> {
    check_recyclable(path)?;
    let path = path.to_path_buf();
    // Le shell exige un fil COM en appartement (STA) : on en crée un dédié.
    std::thread::spawn(move || {
        // SAFETY : initialisation et libération COM sur le même fil.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let result = recycle_sta(&path);
            CoUninitialize();
            result
        }
    })
    .join()
    .unwrap_or_else(|_| Err(Error::Windows(E_ABORT.into())))
}

/// # Safety
/// COM doit être initialisé en appartement sur le fil appelant.
unsafe fn recycle_sta(path: &Path) -> Result<()> {
    let name = wide(path);
    let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
    op.SetOperationFlags(
        FOF_ALLOWUNDO
            | FOF_NOCONFIRMATION
            | FOF_SILENT
            | FOF_NOERRORUI
            | FOFX_EARLYFAILURE
            | FOFX_RECYCLEONDELETE,
    )?;
    let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(name.as_ptr()), None)?;
    let sink: IFileOperationProgressSink = RequireRecycle.into();
    op.DeleteItem(&item, &sink)?;
    op.PerformOperations()?;
    if op.GetAnyOperationsAborted()?.as_bool() || path.exists() {
        return Err(Error::NoRecycleBin("Windows a annulé l’envoi"));
    }
    Ok(())
}

/// Annule toute suppression que Windows ne compte pas faire passer par la Corbeille.
#[implement(IFileOperationProgressSink)]
struct RequireRecycle;

#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for RequireRecycle_Impl {
    fn PreDeleteItem(&self, flags: u32, _item: Ref<IShellItem>) -> windows_core::Result<()> {
        if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
            return Err(E_ABORT.into());
        }
        Ok(())
    }
    fn StartOperations(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> windows_core::Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> windows_core::Result<()> {
        Ok(())
    }
    fn PostRenameItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PreMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PreCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PostDeleteItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> windows_core::Result<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> windows_core::Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> windows_core::Result<()> {
        Ok(())
    }
}
