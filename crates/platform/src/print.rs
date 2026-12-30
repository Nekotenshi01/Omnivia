//! Impression d’images avec les imprimantes enregistrées dans Windows (GDI).

use std::path::Path;

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    CreateDCW, DeleteDC, GetDeviceCaps, SetStretchBltMode, StretchDIBits, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DEVMODEW, DIB_RGB_COLORS, DM_COPIES, DM_IN_BUFFER, DM_IN_PROMPT,
    DM_ORIENTATION, DM_OUT_BUFFER, DM_PAPERSIZE, HALFTONE, HDC, LOGPIXELSX, LOGPIXELSY,
    PHYSICALOFFSETX, PHYSICALOFFSETY, SRCCOPY,
};
use windows::Win32::Graphics::Printing::{
    ClosePrinter, DocumentPropertiesW, EnumPrintersW, GetDefaultPrinterW, OpenPrinterW,
    PRINTER_ATTRIBUTE_WORK_OFFLINE, PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL, PRINTER_HANDLE,
    PRINTER_INFO_2W, PRINTER_STATUS_ERROR, PRINTER_STATUS_OFFLINE, PRINTER_STATUS_PAPER_OUT,
};
use windows::Win32::Storage::Xps::{
    AbortDoc, DeviceCapabilitiesW, EndDoc, EndPage, StartDocW, StartPage, DC_PAPERNAMES, DC_PAPERS,
    DC_PAPERSIZE, DOCINFOW, PRINTER_DEVICE_CAPABILITIES,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows_core::{w, PCWSTR, PWSTR};

use crate::{wide, Error, Result};

#[derive(Debug, Clone)]
pub struct Printer {
    pub name: String,
    pub default: bool,
    /// `offline`, `nopaper` ou `error` quand Windows le signale.
    pub problem: Option<&'static str>,
}

#[derive(Debug, Clone)]
pub struct Paper {
    pub id: i16,
    pub name: String,
    /// Largeur et hauteur en portrait, en millimètres.
    pub size: (f64, f64),
}

/// Réglages du pilote, tels que Windows les rend (structure `DEVMODEW` et ses
/// données propres au pilote).
#[derive(Debug, Clone)]
pub struct Mode(Vec<u64>);

impl Mode {
    fn pointer(&self) -> *const DEVMODEW {
        self.0.as_ptr().cast()
    }

    fn pointer_mut(&mut self) -> *mut DEVMODEW {
        self.0.as_mut_ptr().cast()
    }
}

/// Une page : des pixels BGRA de haut en bas et leur place sur la feuille.
pub struct Page<'a> {
    pub pixels: &'a [u8],
    pub width: u32,
    pub height: u32,
    /// Position et taille sur la feuille, en millimètres.
    pub target: (f64, f64, f64, f64),
}

fn text(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

fn from_wide(value: PWSTR) -> String {
    if value.is_null() {
        return String::new();
    }
    // SAFETY : chaîne terminée par zéro fournie par Windows.
    unsafe { value.to_string() }.unwrap_or_default()
}

fn default_name() -> String {
    let mut size = 0u32;
    // SAFETY : premier appel pour connaître la taille, second avec le tampon.
    unsafe {
        let _ = GetDefaultPrinterW(None, &mut size);
        let mut buffer = vec![0u16; size as usize];
        if size == 0 || !GetDefaultPrinterW(Some(PWSTR(buffer.as_mut_ptr())), &mut size).as_bool() {
            return String::new();
        }
        from_wide(PWSTR(buffer.as_mut_ptr()))
    }
}

pub fn printers() -> Result<Vec<Printer>> {
    let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
    let (mut needed, mut count) = (0u32, 0u32);
    // SAFETY : le premier appel ne sert qu’à connaître la taille.
    let _ = unsafe { EnumPrintersW(flags, None, 2, None, &mut needed, &mut count) };
    if needed == 0 {
        return Ok(Vec::new());
    }
    // Aligné sur 8 octets : le tampon contient des structures.
    let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
    // SAFETY : le tampon a au moins la taille demandée.
    let bytes = unsafe {
        std::slice::from_raw_parts_mut(buffer.as_mut_ptr().cast::<u8>(), needed as usize)
    };
    // SAFETY : tampon valide pour la durée de l’appel.
    unsafe { EnumPrintersW(flags, None, 2, Some(bytes), &mut needed, &mut count)? };
    // SAFETY : Windows a écrit `count` structures au début du tampon.
    let infos = unsafe {
        std::slice::from_raw_parts(buffer.as_ptr().cast::<PRINTER_INFO_2W>(), count as usize)
    };
    let default = default_name();
    Ok(infos
        .iter()
        .map(|info| {
            let name = from_wide(info.pPrinterName);
            let problem = if info.Attributes & PRINTER_ATTRIBUTE_WORK_OFFLINE != 0
                || info.Status & PRINTER_STATUS_OFFLINE != 0
            {
                Some("offline")
            } else if info.Status & PRINTER_STATUS_PAPER_OUT != 0 {
                Some("nopaper")
            } else if info.Status & PRINTER_STATUS_ERROR != 0 {
                Some("error")
            } else {
                None
            };
            Printer {
                default: name == default,
                name,
                problem,
            }
        })
        .collect())
}

/// Nombre d’éléments puis données d’une capacité du pilote.
fn capability<T: Clone + Default>(
    printer: &[u16],
    what: PRINTER_DEVICE_CAPABILITIES,
    per_item: usize,
) -> Result<Vec<T>> {
    let name = PCWSTR(printer.as_ptr());
    // SAFETY : sans tampon, l’appel renvoie le nombre d’éléments.
    let count = unsafe { DeviceCapabilitiesW(name, PCWSTR::null(), what, None, None) };
    let count = usize::try_from(count).map_err(|_| Error::NotFound)?;
    let mut items = vec![T::default(); count * per_item];
    // SAFETY : le tampon a la taille annoncée par le pilote.
    unsafe {
        DeviceCapabilitiesW(
            name,
            PCWSTR::null(),
            what,
            Some(PWSTR(items.as_mut_ptr().cast())),
            None,
        );
    }
    Ok(items)
}

pub fn papers(printer: &str) -> Result<Vec<Paper>> {
    let printer = text(printer);
    let ids: Vec<u16> = capability(&printer, DC_PAPERS, 1)?;
    let names: Vec<u16> = capability(&printer, DC_PAPERNAMES, 64)?;
    // Deux entiers de 32 bits par format, en dixièmes de millimètre.
    let sizes: Vec<i32> = capability(&printer, DC_PAPERSIZE, 2)?;
    Ok(ids
        .iter()
        .zip(names.as_chunks::<64>().0)
        .zip(sizes.as_chunks::<2>().0)
        .filter(|(_, size)| size[0] > 0 && size[1] > 0)
        .map(|((id, name), size)| {
            let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
            Paper {
                id: *id as i16,
                name: String::from_utf16_lossy(&name[..end]),
                size: (f64::from(size[0]) / 10.0, f64::from(size[1]) / 10.0),
            }
        })
        .collect())
}

/// Imprimante ouverte, refermée à la fin.
struct Open(PRINTER_HANDLE);

impl Open {
    fn new(name: &[u16]) -> Result<Self> {
        let mut handle = PRINTER_HANDLE::default();
        // SAFETY : nom terminé par zéro.
        unsafe { OpenPrinterW(PCWSTR(name.as_ptr()), &mut handle, None)? };
        Ok(Self(handle))
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY : poignée ouverte par `new`.
        let _ = unsafe { ClosePrinter(self.0) };
    }
}

/// Appel à `DocumentProperties` : lit, valide ou fait saisir les réglages.
fn properties(
    owner: Option<HWND>,
    printer: &Open,
    name: &[u16],
    output: Option<*mut DEVMODEW>,
    input: Option<*const DEVMODEW>,
    flags: u32,
) -> i32 {
    // SAFETY : les tampons ont la taille rendue par le pilote.
    unsafe {
        DocumentPropertiesW(
            owner,
            printer.0,
            PCWSTR(name.as_ptr()),
            output,
            input,
            flags,
        )
    }
}

fn default_mode(printer: &Open, name: &[u16]) -> Result<Mode> {
    let size = properties(None, printer, name, None, None, 0);
    let size = usize::try_from(size).map_err(|_| Error::NotFound)?;
    let mut mode = Mode(vec![0; size.div_ceil(8).max(1)]);
    let done = properties(
        None,
        printer,
        name,
        Some(mode.pointer_mut()),
        None,
        DM_OUT_BUFFER.0,
    );
    if done < 0 {
        return Err(Error::NotFound);
    }
    Ok(mode)
}

/// Réglages avancés du pilote, dans sa propre fenêtre. `None` si annulé.
pub fn settings(owner: isize, printer: &str, current: Option<&Mode>) -> Result<Option<Mode>> {
    let name = text(printer);
    let open = Open::new(&name)?;
    let input = match current {
        Some(mode) => mode.clone(),
        None => default_mode(&open, &name)?,
    };
    let mut output = input.clone();
    let answer = properties(
        Some(HWND(owner as *mut _)),
        &open,
        &name,
        Some(output.pointer_mut()),
        Some(input.pointer()),
        (DM_IN_PROMPT | DM_IN_BUFFER | DM_OUT_BUFFER).0,
    );
    match answer {
        1 => Ok(Some(output)),
        2 => Ok(None),
        _ => Err(Error::NotFound),
    }
}

/// Réglages retenus : ceux de l’utilisateur, avec le papier et l’orientation
/// choisis dans Omnivia, validés par le pilote.
fn prepared(printer: &str, base: Option<&Mode>, paper: i16, landscape: bool) -> Result<Mode> {
    let name = text(printer);
    let open = Open::new(&name)?;
    let mut mode = match base {
        Some(mode) => mode.clone(),
        None => default_mode(&open, &name)?,
    };
    // SAFETY : le tampon commence par une structure DEVMODEW remplie par le pilote.
    unsafe {
        let devmode = &mut *mode.pointer_mut();
        devmode.dmFields |= DM_PAPERSIZE | DM_ORIENTATION | DM_COPIES;
        devmode.Anonymous1.Anonymous1.dmPaperSize = paper;
        devmode.Anonymous1.Anonymous1.dmOrientation = if landscape { 2 } else { 1 };
        // Les copies sont des pages répétées : tous les pilotes les respectent.
        devmode.Anonymous1.Anonymous1.dmCopies = 1;
    }
    let input = mode.clone();
    let done = properties(
        None,
        &open,
        &name,
        Some(mode.pointer_mut()),
        Some(input.pointer()),
        (DM_IN_BUFFER | DM_OUT_BUFFER).0,
    );
    if done < 0 {
        return Err(Error::NotFound);
    }
    Ok(mode)
}

/// Contexte d’impression, détruit à la fin.
struct Device(HDC);

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY : contexte créé par `print`.
        let _ = unsafe { DeleteDC(self.0) };
    }
}

fn pixels_of(millimetres: f64, dots_per_inch: i32) -> i32 {
    // Une feuille ne dépasse pas quelques dizaines de milliers de points.
    (millimetres * f64::from(dots_per_inch) / 25.4).round() as i32
}

fn draw(device: &Device, page: &Page<'_>) -> Result<()> {
    let width = i32::try_from(page.width).map_err(|_| Error::NotFound)?;
    let height = i32::try_from(page.height).map_err(|_| Error::NotFound)?;
    if page.pixels.len() < page.width as usize * page.height as usize * 4 {
        return Err(Error::NotFound);
    }
    // SAFETY : contexte valide.
    let caps = |what| unsafe { GetDeviceCaps(Some(device.0), what) };
    let (dpi_x, dpi_y) = (caps(LOGPIXELSX), caps(LOGPIXELSY));
    let (x, y, w, h) = page.target;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            // Négatif : la première ligne est celle du haut.
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY : le tampon couvre `width` × `height` pixels de 4 octets.
    let lines = unsafe {
        SetStretchBltMode(device.0, HALFTONE);
        StretchDIBits(
            device.0,
            // L’origine du contexte est le coin de la zone imprimable.
            pixels_of(x, dpi_x) - caps(PHYSICALOFFSETX),
            pixels_of(y, dpi_y) - caps(PHYSICALOFFSETY),
            pixels_of(w, dpi_x),
            pixels_of(h, dpi_y),
            0,
            0,
            width,
            height,
            Some(page.pixels.as_ptr().cast()),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        )
    };
    if lines == 0 {
        return Err(Error::Windows(windows_core::Error::from_win32()));
    }
    Ok(())
}

/// Ce qu’on demande à l’imprimante.
pub struct Job<'a> {
    pub printer: &'a str,
    /// Réglages avancés saisis par l’utilisateur.
    pub mode: Option<&'a Mode>,
    pub paper: i16,
    pub landscape: bool,
    pub copies: u32,
    pub title: &'a str,
    /// Écrit dans un fichier (essais avec « Microsoft Print to PDF »).
    pub output: Option<&'a Path>,
}

/// Envoie les copies à la file d’impression.
pub fn print(job: &Job<'_>, page: &Page<'_>) -> Result<()> {
    let Job {
        printer,
        mode,
        paper,
        landscape,
        copies,
        title,
        output,
    } = *job;
    let mode = prepared(printer, mode, paper, landscape)?;
    let name = text(printer);
    // SAFETY : chaînes et réglages vivants pendant l’appel.
    let device = Device(unsafe {
        CreateDCW(
            PCWSTR::null(),
            PCWSTR(name.as_ptr()),
            PCWSTR::null(),
            Some(mode.pointer()),
        )
    });
    if device.0.is_invalid() {
        return Err(Error::Windows(windows_core::Error::from_win32()));
    }
    let title = text(title);
    let output = output.map(wide);
    let document = DOCINFOW {
        cbSize: size_of::<DOCINFOW>() as i32,
        lpszDocName: PCWSTR(title.as_ptr()),
        lpszOutput: output
            .as_ref()
            .map_or(PCWSTR::null(), |o| PCWSTR(o.as_ptr())),
        ..Default::default()
    };
    // SAFETY : `document` et ses chaînes sont vivants ; chaque appel suit l’ordre GDI.
    unsafe {
        if StartDocW(device.0, &document) <= 0 {
            return Err(Error::Windows(windows_core::Error::from_win32()));
        }
        for _ in 0..copies {
            let done = StartPage(device.0) > 0 && draw(&device, page).is_ok();
            if !done || EndPage(device.0) <= 0 {
                AbortDoc(device.0);
                return Err(Error::Windows(windows_core::Error::from_win32()));
            }
        }
        if EndDoc(device.0) <= 0 {
            return Err(Error::Windows(windows_core::Error::from_win32()));
        }
    }
    Ok(())
}

const IMAGE_EXTENSIONS: [&str; 7] = ["jpg", "jpeg", "png", "bmp", "gif", "tif", "tiff"];

/// Assistant d’impression de Windows (prototype de l’étape 02). Limité aux
/// images : le verbe « print » d’un autre type lancerait un programme non maîtrisé.
pub fn print_image(path: &Path) -> Result<()> {
    let is_image = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| IMAGE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()));
    if !path.is_file() || !is_image {
        return Err(Error::NotFound);
    }
    let name = wide(path);
    // SAFETY : chaînes terminées par zéro, vivantes pendant l’appel.
    let code = unsafe {
        ShellExecuteW(
            None,
            w!("print"),
            PCWSTR(name.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if code.0 as isize <= 32 {
        return Err(Error::Windows(windows_core::Error::from_win32()));
    }
    Ok(())
}
