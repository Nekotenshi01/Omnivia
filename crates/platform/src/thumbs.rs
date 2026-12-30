//! Miniatures fournies par Windows : indique les formats que le système sait décoder.

use std::path::Path;

use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::DeleteObject;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_THUMBNAILONLY,
};
use windows_core::PCWSTR;

use crate::{wide, Result};

/// Vrai si Windows produit une vraie miniature (et pas seulement une icône).
pub fn has_thumbnail(path: &Path) -> Result<bool> {
    let name = wide(path);
    std::thread::spawn(move || {
        // SAFETY : COM initialisé et libéré sur ce fil ; le bitmap reçu est détruit.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let found = SHCreateItemFromParsingName::<_, _, IShellItemImageFactory>(
                PCWSTR(name.as_ptr()),
                None,
            )
            .and_then(|f| f.GetImage(SIZE { cx: 256, cy: 256 }, SIIGBF_THUMBNAILONLY));
            let ok = match found {
                Ok(bitmap) => {
                    let _ = DeleteObject(bitmap.into());
                    true
                }
                Err(_) => false,
            };
            CoUninitialize();
            Ok(ok)
        }
    })
    .join()
    .unwrap_or(Ok(false))
}
