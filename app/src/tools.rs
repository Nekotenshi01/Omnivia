//! Retouche, déplacements et suppressions demandés depuis la page. Les fichiers
//! sont désignés par leur identifiant ; les chemins choisis dans la fenêtre de
//! Windows restent de ce côté (SEC-02).

use std::path::PathBuf;
use std::sync::Mutex;

use omnivia_core::{filename, media::Media};
use omnivia_indexer::ops;
use omnivia_media::edit::{self, Edit, Format};
use omnivia_store::{Folder, Store};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::organize::{release, trash, work, Answer};

/// Côté de l’image d’aperçu.
const PREVIEW: u32 = 900;
/// Fichiers traités par une seule demande.
const BATCH: usize = 500;

/// Image décodée pour la retouche, et fichiers choisis en attente d’ajout.
#[derive(Default)]
pub struct Workbench {
    image: Mutex<Option<(i64, i64, omnivia_media::edit::Source)>>,
    picked: Mutex<Vec<PathBuf>>,
}

fn source(store: &Store, id: i64) -> ops::Result<omnivia_store::FileRecord> {
    let record = store.file(id)?;
    if record.media != Media::Image || record.state != "present" {
        return Err(omnivia_media::Error::Unsupported.into());
    }
    Ok(record)
}

#[derive(Serialize)]
pub struct EditInfo {
    name: String,
    width: u32,
    height: u32,
    /// Nom proposé pour la copie, sans extension.
    copy: String,
    format: &'static str,
}

/// Ouvre l’image et la garde en mémoire le temps de la retouche.
#[tauri::command]
pub async fn edit_open(app: AppHandle, id: i64) -> Answer<EditInfo> {
    let handle = app.clone();
    work(app, move |store, _| {
        let record = source(store, id)?;
        let image = edit::load(&record.path)?;
        let (width, height) = (image.width(), image.height());
        let name = record
            .path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let stem = record
            .path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
        let extension = record
            .path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase());
        let format = match extension.as_deref() {
            Some("png" | "gif") => "png",
            Some("webp") => "webp",
            Some("tif" | "tiff") => "tiff",
            Some("bmp") => "bmp",
            _ => "jpeg",
        };
        let info = EditInfo {
            name: name.into_owned(),
            width,
            height,
            copy: format!("{stem} (retouche)"),
            format,
        };
        if let Ok(mut slot) = handle.state::<Workbench>().image.lock() {
            *slot = Some((id, record.modified_at, image));
        }
        Ok(info)
    })
    .await
}

#[tauri::command]
pub async fn edit_preview(app: AppHandle, id: i64, edit: Edit) -> Answer<tauri::ipc::Response> {
    let handle = app.clone();
    work(app, move |_, _| {
        let image = handle
            .state::<Workbench>()
            .image
            .lock()
            .ok()
            .and_then(|slot| {
                slot.as_ref()
                    .filter(|(open, ..)| *open == id)
                    .map(|(_, _, image)| image.clone())
            })
            .ok_or(ops::Error::Changed)?;
        Ok(edit::preview(image, &edit, PREVIEW)?)
    })
    .await
    .map(tauri::ipc::Response::new)
}

#[derive(Serialize)]
pub struct Saved {
    name: String,
    warnings: Vec<&'static str>,
}

/// Enregistre une copie à côté de l’original, qui n’est pas touché.
#[tauri::command]
pub async fn edit_save(
    app: AppHandle,
    id: i64,
    edit: Edit,
    format: Format,
    name: String,
) -> Answer<Saved> {
    work(app, move |store, _| {
        let record = source(store, id)?;
        let name = format!("{}.{}", name.trim(), format.extension());
        filename::validate(&name).map_err(|_| ops::Error::BadName)?;
        if store.matcher()?.excludes_name(&name) {
            return Err(ops::Error::Excluded);
        }
        let destination = record.path.with_file_name(&name);
        if std::fs::symlink_metadata(&destination).is_ok() {
            return Err(ops::Error::NameTaken);
        }
        let warnings = edit::export(&record.path, &edit, format, &destination)?;
        Ok(Saved { name, warnings })
    })
    .await
}

#[tauri::command]
pub async fn get_folders(app: AppHandle) -> Answer<Vec<Folder>> {
    work(app, |store, _| Ok(store.folders()?)).await
}

/// Ce qui n’a pas pu être fait, fichier par fichier.
#[derive(Serialize)]
pub struct Failure {
    id: i64,
    name: String,
    code: &'static str,
}

#[derive(Serialize)]
pub struct Batch {
    done: usize,
    failed: Vec<Failure>,
}

async fn batch(
    app: AppHandle,
    ids: Vec<i64>,
    action: impl Fn(&Store, i64) -> ops::Result<()> + Send + 'static,
) -> Answer<Batch> {
    for id in ids.iter().take(BATCH) {
        release(&app, *id).await;
    }
    work(app, move |store, _| {
        let mut result = Batch {
            done: 0,
            failed: Vec::new(),
        };
        // Un échec n’arrête pas les autres ; chacun est signalé.
        for id in ids.into_iter().take(BATCH) {
            let name = store.file(id).map_or_else(
                |_| String::new(),
                |r| {
                    r.path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                },
            );
            match action(store, id) {
                Ok(()) => result.done += 1,
                Err(error) => result.failed.push(Failure {
                    id,
                    name,
                    code: error.code(),
                }),
            }
        }
        Ok(result)
    })
    .await
}

/// `name` ne sert que pour un fichier seul, après un conflit.
#[tauri::command]
pub async fn move_files(
    app: AppHandle,
    ids: Vec<i64>,
    folder: i64,
    name: Option<String>,
) -> Answer<Batch> {
    let single = ids.len() == 1;
    batch(app, ids, move |store, id| {
        ops::move_to(
            store,
            id,
            folder,
            name.as_deref().filter(|_| single),
            &trash,
        )
    })
    .await
}

#[tauri::command]
pub async fn remove_from_album(app: AppHandle, ids: Vec<i64>) -> Answer<Batch> {
    batch(app, ids, |store, id| {
        ops::move_to_root(store, id, None, &trash)
    })
    .await
}

/// Retire des fichiers de la bibliothèque sans toucher au disque.
#[tauri::command]
pub async fn hide_files(app: AppHandle, ids: Vec<i64>) -> Answer<Batch> {
    let handle = app.clone();
    let result = batch(app, ids, |store, id| match store.hide(id) {
        // Déjà partie avec une autre copie du même contenu.
        Err(omnivia_store::Error::NotFound) if id > 0 => Ok(()),
        done => Ok(done?),
    })
    .await;
    crate::commands::reload(&handle.state::<crate::Library>());
    result
}

#[tauri::command]
pub async fn trash_files(app: AppHandle, ids: Vec<i64>) -> Answer<Batch> {
    batch(app, ids, |store, id| ops::trash_file(store, id, &trash)).await
}

/// Une image choisie par l’utilisateur, pour servir de pochette.
pub fn choose_image(app: &AppHandle) -> Option<PathBuf> {
    if cfg!(debug_assertions) {
        if let Some(list) = std::env::var_os("OMNIVIA_TEST_PICK") {
            return std::env::split_paths(&list).next();
        }
    }
    app.dialog()
        .file()
        .add_filter(
            "Images",
            &[
                "jpg", "jpeg", "png", "webp", "bmp", "gif", "tif", "tiff", "heic",
            ],
        )
        .blocking_pick_file()
        .and_then(|file| file.into_path().ok())
}

fn choose(app: &AppHandle) -> Vec<PathBuf> {
    // Seulement pour les essais : la fenêtre de Windows ne s’automatise pas.
    if cfg!(debug_assertions) {
        if let Some(list) = std::env::var_os("OMNIVIA_TEST_PICK") {
            return std::env::split_paths(&list).collect();
        }
    }
    app.dialog()
        .file()
        .blocking_pick_files()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|file| file.into_path().ok())
        .collect()
}

/// Fait choisir des fichiers ; seuls leurs noms reviennent à la page.
#[tauri::command]
pub async fn pick_files(app: AppHandle) -> Answer<Vec<String>> {
    tauri::async_runtime::spawn_blocking(move || {
        let chosen: Vec<PathBuf> = choose(&app).into_iter().take(BATCH).collect();
        let names = chosen
            .iter()
            .map(|p| {
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        let bench = app.state::<Workbench>();
        *bench.picked.lock().map_err(|_| "database")? = chosen;
        Ok(names)
    })
    .await
    .map_err(|_| "database")?
}

/// Déplace dans l’album les fichiers choisis, après confirmation.
#[tauri::command]
pub async fn import_files(
    app: AppHandle,
    bench: State<'_, Workbench>,
    folder: i64,
) -> Answer<Batch> {
    let picked = std::mem::take(&mut *bench.picked.lock().map_err(|_| "database")?);
    work(app, move |store, _| {
        let mut result = Batch {
            done: 0,
            failed: Vec::new(),
        };
        for path in picked {
            match ops::import(store, folder, &path, &trash) {
                Ok(()) => result.done += 1,
                Err(error) => result.failed.push(Failure {
                    id: 0,
                    name: path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    code: error.code(),
                }),
            }
        }
        Ok(result)
    })
    .await
}
