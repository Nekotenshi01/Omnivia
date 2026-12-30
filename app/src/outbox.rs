//! Partage et impression. Omnivia confie les fichiers à Windows ou à un autre
//! programme : il n’annonce jamais qu’un envoi ou une page a abouti.

use std::path::PathBuf;
#[cfg(windows)]
use std::sync::Mutex;

use omnivia_core::media::Media;
use omnivia_core::print::{self, Fit};
use omnivia_indexer::ops;
use omnivia_store::{FileRecord, Store};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
#[cfg(windows)]
use tauri::Manager;

use crate::organize::{work, Answer};

const MAX_FILES: usize = 100;
const MAX_COPIES: u32 = 99;

/// Fichiers vérifiés avant de sortir d’Omnivia : présents, inchangés, lisibles.
fn checked(store: &Store, ids: &[i64]) -> ops::Result<Vec<FileRecord>> {
    if ids.is_empty() || ids.len() > MAX_FILES {
        return Err(omnivia_media::Error::Unsupported.into());
    }
    ids.iter()
        .map(|id| {
            let record = store.file(*id)?;
            let info = std::fs::metadata(&record.path).map_err(|_| ops::Error::Changed)?;
            if record.state != "present"
                || !info.is_file()
                || i64::try_from(info.len()).ok() != Some(record.size)
            {
                return Err(ops::Error::Changed);
            }
            std::fs::File::open(&record.path)?;
            Ok(record)
        })
        .collect()
}

/// Dossier des essais : remplace, hors de Windows, les programmes absents.
#[cfg(not(windows))]
fn test_dir(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable)
        .filter(|_| cfg!(debug_assertions))
        .map(PathBuf::from)
}

fn localsend_found() -> bool {
    #[cfg(windows)]
    {
        omnivia_platform::outbox::localsend().is_some()
    }
    #[cfg(not(windows))]
    {
        test_dir("OMNIVIA_TEST_SHARE").is_some_and(|d| d.join("localsend").exists())
    }
}

#[derive(Serialize)]
pub struct ShareInfo {
    names: Vec<String>,
    size: i64,
    /// Au moins une photo dit où elle a été prise.
    located: bool,
    localsend: bool,
}

#[tauri::command]
pub async fn share_info(app: AppHandle, ids: Vec<i64>) -> Answer<ShareInfo> {
    work(app, move |store, _| {
        let files = checked(store, &ids)?;
        Ok(ShareInfo {
            names: files
                .iter()
                .map(|f| {
                    f.path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                })
                .collect(),
            size: files.iter().map(|f| f.size).sum(),
            located: files
                .iter()
                .any(|f| f.media == Media::Image && omnivia_media::has_location(&f.path)),
            localsend: localsend_found(),
        })
    })
    .await
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    Localsend,
    Gmail,
    Windows,
}

const GMAIL_COMPOSE: &str = "https://mail.google.com/mail/?view=cm&fs=1";

/// Jeton du gestionnaire de partage précédent.
#[cfg(windows)]
#[derive(Default)]
pub struct Shared(Mutex<Option<i64>>);

#[cfg(not(windows))]
#[derive(Default)]
pub struct Shared {}

#[cfg(windows)]
fn hand_over(app: &AppHandle, target: Target, paths: Vec<PathBuf>) -> Result<(), &'static str> {
    use omnivia_platform::{open, outbox, share};
    match target {
        Target::Localsend => {
            let program = outbox::localsend().ok_or("no_localsend")?;
            std::process::Command::new(program)
                .args(&paths)
                .spawn()
                .map(drop)
                .map_err(|_| "share_failed")
        }
        Target::Gmail => {
            open::with_default(std::path::Path::new(GMAIL_COMPOSE)).map_err(|_| "share_failed")?;
            outbox::reveal(&paths).map_err(|_| "share_failed")
        }
        Target::Windows => {
            let files = paths
                .iter()
                .map(|p| share::storage_item(p))
                .collect::<omnivia_platform::Result<Vec<_>>>()
                .map_err(|_| "share_failed")?;
            let window = app.get_webview_window("main").ok_or("share_failed")?;
            let hwnd = window.hwnd().map_err(|_| "share_failed")?.0 as isize;
            let (sender, receiver) = std::sync::mpsc::channel();
            let handle = app.clone();
            // La feuille de partage appartient à la fenêtre : son fil l’ouvre.
            app.run_on_main_thread(move || {
                let state = handle.state::<Shared>();
                let done = state
                    .0
                    .lock()
                    .map_err(|_| "share_failed")
                    .and_then(|mut token| {
                        let new = share::show(hwnd, files, *token).map_err(|_| "share_failed")?;
                        *token = Some(new);
                        Ok(())
                    });
                let _ = sender.send(done);
            })
            .map_err(|_| "share_failed")?;
            receiver.recv().map_err(|_| "share_failed")?
        }
    }
}

#[cfg(not(windows))]
fn hand_over(_app: &AppHandle, target: Target, paths: Vec<PathBuf>) -> Result<(), &'static str> {
    use std::io::Write;
    let dir = test_dir("OMNIVIA_TEST_SHARE").ok_or("share_failed")?;
    let program = match target {
        Target::Localsend if !localsend_found() => return Err("no_localsend"),
        Target::Localsend => "localsend",
        Target::Gmail => GMAIL_COMPOSE,
        Target::Windows => "windows",
    };
    let mut log = std::fs::File::options()
        .append(true)
        .create(true)
        .open(dir.join("partages.txt"))
        .map_err(|_| "share_failed")?;
    for path in paths {
        writeln!(log, "{program} {}", path.display()).map_err(|_| "share_failed")?;
    }
    Ok(())
}

#[tauri::command]
pub async fn share_files(app: AppHandle, ids: Vec<i64>, target: Target) -> Answer<()> {
    let paths = work(app.clone(), move |store, _| {
        Ok(checked(store, &ids)?.into_iter().map(|f| f.path).collect())
    })
    .await?;
    tauri::async_runtime::spawn_blocking(move || hand_over(&app, target, paths))
        .await
        .map_err(|_| "share_failed")?
}

#[derive(Serialize)]
pub struct PrinterInfo {
    name: String,
    default: bool,
    problem: Option<&'static str>,
}

#[derive(Serialize)]
pub struct PaperInfo {
    id: i16,
    name: String,
    width: f64,
    height: f64,
}

/// Réglages avancés saisis, par imprimante.
#[derive(Default)]
pub struct Printing {
    #[cfg(windows)]
    modes: Mutex<std::collections::HashMap<String, omnivia_platform::print::Mode>>,
}

#[cfg(windows)]
fn list_printers() -> Result<Vec<PrinterInfo>, &'static str> {
    Ok(omnivia_platform::print::printers()
        .map_err(|_| "printer_failed")?
        .into_iter()
        .map(|p| PrinterInfo {
            name: p.name,
            default: p.default,
            problem: p.problem,
        })
        .collect())
}

#[cfg(not(windows))]
fn list_printers() -> Result<Vec<PrinterInfo>, &'static str> {
    Ok(test_dir("OMNIVIA_TEST_PRINT")
        .map(|_| {
            vec![
                PrinterInfo {
                    name: "Imprimante d’essai".into(),
                    default: true,
                    problem: None,
                },
                PrinterInfo {
                    name: "Imprimante éteinte".into(),
                    default: false,
                    problem: Some("offline"),
                },
            ]
        })
        .unwrap_or_default())
}

#[cfg(windows)]
fn list_papers(printer: &str) -> Result<Vec<PaperInfo>, &'static str> {
    Ok(omnivia_platform::print::papers(printer)
        .map_err(|_| "printer_failed")?
        .into_iter()
        .map(|p| PaperInfo {
            id: p.id,
            name: p.name,
            width: p.size.0,
            height: p.size.1,
        })
        .collect())
}

#[cfg(not(windows))]
fn list_papers(_printer: &str) -> Result<Vec<PaperInfo>, &'static str> {
    Ok(vec![
        PaperInfo {
            id: 9,
            name: "A4".into(),
            width: 210.0,
            height: 297.0,
        },
        PaperInfo {
            id: 11,
            name: "A5".into(),
            width: 148.0,
            height: 210.0,
        },
    ])
}

async fn blocking<T: Send + 'static>(
    action: impl FnOnce() -> Result<T, &'static str> + Send + 'static,
) -> Answer<T> {
    tauri::async_runtime::spawn_blocking(action)
        .await
        .map_err(|_| "printer_failed")?
}

#[tauri::command]
pub async fn get_printers() -> Answer<Vec<PrinterInfo>> {
    blocking(list_printers).await
}

#[tauri::command]
pub async fn get_papers(printer: String) -> Answer<Vec<PaperInfo>> {
    blocking(move || list_papers(&printer)).await
}

/// Ouvre la fenêtre de réglages du pilote.
#[tauri::command]
pub async fn printer_settings(app: AppHandle, printer: String) -> Answer<bool> {
    #[cfg(windows)]
    {
        let window = app.get_webview_window("main").ok_or("printer_failed")?;
        let hwnd = window.hwnd().map_err(|_| "printer_failed")?.0 as isize;
        blocking(move || {
            let state = app.state::<Printing>();
            let current = state
                .modes
                .lock()
                .map_err(|_| "printer_failed")?
                .get(&printer)
                .cloned();
            let chosen = omnivia_platform::print::settings(hwnd, &printer, current.as_ref())
                .map_err(|_| "printer_failed")?;
            let kept = chosen.is_some();
            if let Some(mode) = chosen {
                state
                    .modes
                    .lock()
                    .map_err(|_| "printer_failed")?
                    .insert(printer, mode);
            }
            Ok(kept)
        })
        .await
    }
    #[cfg(not(windows))]
    {
        let _ = (app, printer);
        Err("printer_failed")
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Order {
    printer: String,
    paper: i16,
    landscape: bool,
    margin: f64,
    fit: Fit,
    copies: u32,
}

#[derive(Serialize)]
pub struct Sheet {
    page: (f64, f64),
    target: [f64; 4],
    source: [f64; 4],
}

fn image_record(store: &Store, id: i64) -> ops::Result<FileRecord> {
    let record = checked(store, &[id])?.remove(0);
    if record.media != Media::Image {
        return Err(omnivia_media::Error::Unsupported.into());
    }
    Ok(record)
}

/// Mise en page montrée par l’aperçu : la même que celle de l’impression.
#[tauri::command]
pub fn print_layout(
    image: (u32, u32),
    paper: (f64, f64),
    landscape: bool,
    margin: f64,
    fit: Fit,
) -> Answer<Sheet> {
    let found = print::layout(image, paper, landscape, margin, fit).ok_or("bad_margins")?;
    let rect = |r: print::Rect| [r.x, r.y, r.width, r.height];
    Ok(Sheet {
        page: found.page,
        target: rect(found.target),
        source: rect(found.source),
    })
}

#[cfg(windows)]
fn send(app: &AppHandle, record: &FileRecord, order: &Order) -> Result<(), &'static str> {
    use omnivia_platform::print::{print as send_job, Job, Page};
    let printer = list_printers()?
        .into_iter()
        .find(|p| p.name == order.printer)
        .ok_or("printer_failed")?;
    if printer.problem.is_some() {
        return Err("printer_offline");
    }
    let paper = list_papers(&order.printer)?
        .into_iter()
        .find(|p| p.id == order.paper)
        .ok_or("printer_failed")?;
    let image = omnivia_media::edit::load(&record.path).map_err(|_| "unreadable")?;
    let layout = print::layout(
        (image.width(), image.height()),
        (paper.width, paper.height),
        order.landscape,
        order.margin,
        order.fit,
    )
    .ok_or("bad_margins")?;
    let (pixels, width, height) = omnivia_media::edit::printable(image, layout.source);
    let mode = app
        .state::<Printing>()
        .modes
        .lock()
        .map_err(|_| "printer_failed")?
        .get(&order.printer)
        .cloned();
    let target = layout.target;
    send_job(
        &Job {
            printer: &order.printer,
            mode: mode.as_ref(),
            paper: order.paper,
            landscape: order.landscape,
            copies: order.copies,
            title: "Omnivia",
            output: None,
        },
        &Page {
            pixels: &pixels,
            width,
            height,
            target: (target.x, target.y, target.width, target.height),
        },
    )
    .map_err(|_| "printer_failed")
}

#[cfg(not(windows))]
fn send(_app: &AppHandle, record: &FileRecord, order: &Order) -> Result<(), &'static str> {
    let dir = test_dir("OMNIVIA_TEST_PRINT").ok_or("printer_failed")?;
    let printer = list_printers()?
        .into_iter()
        .find(|p| p.name == order.printer)
        .ok_or("printer_failed")?;
    if printer.problem.is_some() {
        return Err("printer_offline");
    }
    let image = omnivia_media::edit::load(&record.path).map_err(|_| "unreadable")?;
    let layout = print::layout(
        (image.width(), image.height()),
        (210.0, 297.0),
        order.landscape,
        order.margin,
        order.fit,
    )
    .ok_or("bad_margins")?;
    let (_, width, height) = omnivia_media::edit::printable(image, layout.source);
    std::fs::write(
        dir.join("impression.txt"),
        format!(
            "{} copies={} papier={} paysage={} image={width}x{height}",
            order.printer, order.copies, order.paper, order.landscape
        ),
    )
    .map_err(|_| "printer_failed")
}

#[tauri::command]
pub async fn print_image(app: AppHandle, id: i64, order: Order) -> Answer<()> {
    if !(1..=MAX_COPIES).contains(&order.copies) {
        return Err("bad_copies");
    }
    let record = work(app.clone(), move |store, _| image_record(store, id)).await?;
    blocking(move || send(&app, &record, &order)).await
}
