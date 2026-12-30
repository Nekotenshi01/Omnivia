//! Miniatures fournies par Windows : indique les formats que le système sait décoder.

use std::path::Path;

use windows::Win32::Foundation::{E_FAIL, SIZE};
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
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

/// Image réduite fournie par Windows (vidéos, HEIC…), en RVBA de haut en bas.
pub fn rgba(path: &Path, size: i32) -> Result<(u32, u32, Vec<u8>)> {
    let name = wide(path);
    std::thread::spawn(move || {
        // SAFETY : COM initialisé et libéré sur ce fil.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let result = SHCreateItemFromParsingName::<_, _, IShellItemImageFactory>(
                PCWSTR(name.as_ptr()),
                None,
            )
            .and_then(|f| f.GetImage(SIZE { cx: size, cy: size }, SIIGBF_THUMBNAILONLY))
            .and_then(|bitmap| {
                let pixels = pixels(bitmap);
                let _ = DeleteObject(bitmap.into());
                pixels
            });
            CoUninitialize();
            Ok(result?)
        }
    })
    .join()
    .unwrap_or_else(|_| Err(windows_core::Error::from(E_FAIL).into()))
}

/// # Safety
/// `bitmap` doit être un objet GDI valide.
unsafe fn pixels(bitmap: HBITMAP) -> windows_core::Result<(u32, u32, Vec<u8>)> {
    let mut info = BITMAP::default();
    let size = size_of::<BITMAP>() as i32;
    if GetObjectW(bitmap.into(), size, Some((&raw mut info).cast())) == 0 {
        return Err(E_FAIL.into());
    }
    let (width, height) = (info.bmWidth.unsigned_abs(), info.bmHeight.unsigned_abs());
    let mut header = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: info.bmWidth,
            // Négatif : lignes de haut en bas.
            biHeight: -info.bmHeight.abs(),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut data = vec![0_u8; width as usize * height as usize * 4];
    let screen = GetDC(None);
    let lines = GetDIBits(
        screen,
        bitmap,
        0,
        height,
        Some(data.as_mut_ptr().cast()),
        &mut header,
        DIB_RGB_COLORS,
    );
    ReleaseDC(None, screen);
    if lines == 0 {
        return Err(E_FAIL.into());
    }
    for pixel in data.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    Ok((width, height, data))
}
