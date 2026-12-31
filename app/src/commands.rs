//! Commandes appelées par l’interface. Aucun chemin libre ne vient de la page :
//! les dossiers sont choisis dans la boîte de dialogue du système (SEC-02).

use omnivia_core::exclusion::ExclusionKind;
use omnivia_core::settings::Settings;
use omnivia_indexer::Status;
use omnivia_store::{Album, Error, Exclusion, Problem, Root, Store, Summary};
use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::{log, Library};

#[derive(Serialize)]
pub struct AppState {
    version: &'static str,
    settings: Settings,
    roots: Vec<Root>,
    exclusions: Vec<Exclusion>,
}

/// L’erreur renvoyée à la page est un code, traduit par elle.
type Answer<T> = Result<T, &'static str>;

fn with_store<T>(
    library: &Library,
    action: impl FnOnce(&Store) -> omnivia_store::Result<T>,
) -> Answer<T> {
    let guard = library.store.lock().map_err(|_| "database")?;
    let store = guard.as_ref().map_err(|code| *code)?;
    action(store).map_err(|error: Error| {
        log::write(&error.to_string());
        error.code()
    })
}

/// L’analyse reprend avec les nouveaux emplacements et exclusions.
pub(crate) fn reload(library: &Library) {
    if let Some(indexer) = &library.indexer {
        indexer.reload();
    }
}

fn snapshot(library: &Library) -> Answer<AppState> {
    with_store(library, |store| {
        Ok(AppState {
            version: env!("CARGO_PKG_VERSION"),
            settings: store.settings()?,
            roots: store.roots()?,
            exclusions: store.exclusions()?,
        })
    })
}

#[tauri::command]
pub async fn get_state(library: State<'_, Library>) -> Answer<AppState> {
    snapshot(&library)
}

#[tauri::command]
pub async fn save_settings(library: State<'_, Library>, settings: Settings) -> Answer<()> {
    with_store(&library, |store| store.save_settings(settings))
}

async fn pick_folder(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.dialog()
        .file()
        .blocking_pick_folder()
        .and_then(|folder| folder.into_path().ok())
}

#[tauri::command]
pub async fn add_root(app: AppHandle, library: State<'_, Library>) -> Answer<AppState> {
    if let Some(path) = pick_folder(&app).await {
        with_store(&library, |store| store.add_custom_root(&path))?;
        reload(&library);
    }
    snapshot(&library)
}

#[tauri::command]
pub async fn set_root_enabled(
    library: State<'_, Library>,
    id: i64,
    enabled: bool,
) -> Answer<AppState> {
    with_store(&library, |store| store.set_root_enabled(id, enabled))?;
    reload(&library);
    snapshot(&library)
}

#[tauri::command]
pub async fn remove_root(library: State<'_, Library>, id: i64) -> Answer<AppState> {
    with_store(&library, |store| store.remove_root(id))?;
    reload(&library);
    snapshot(&library)
}

#[tauri::command]
pub async fn add_folder_exclusion(app: AppHandle, library: State<'_, Library>) -> Answer<AppState> {
    if let Some(path) = pick_folder(&app).await {
        with_store(&library, |store| store.add_folder_exclusion(&path))?;
        reload(&library);
    }
    snapshot(&library)
}

#[tauri::command]
pub async fn add_exclusion(
    library: State<'_, Library>,
    kind: ExclusionKind,
    value: String,
) -> Answer<AppState> {
    with_store(&library, |store| store.add_pattern_exclusion(kind, &value))?;
    reload(&library);
    snapshot(&library)
}

#[tauri::command]
pub async fn remove_exclusion(library: State<'_, Library>, id: i64) -> Answer<AppState> {
    with_store(&library, |store| store.remove_exclusion(id))?;
    reload(&library);
    snapshot(&library)
}

/// Fichiers affichés par dossier à chaque demande.
const PAGE: i64 = 200;

#[derive(Serialize)]
pub struct Index {
    status: Status,
    summary: Summary,
    /// Pochettes choisies : fichier et moment du choix.
    artworks: std::collections::HashMap<i64, i64>,
}

#[tauri::command]
pub async fn get_index(library: State<'_, Library>) -> Answer<Index> {
    let status = library.indexer.as_ref().ok_or("database")?.status();
    with_store(&library, |store| {
        Ok(Index {
            status,
            summary: store.summary()?,
            artworks: store.artworks()?,
        })
    })
}

/// Base endommagée : elle est renommée, jamais effacée, puis l’application se
/// ferme. Une base neuve sera créée au prochain démarrage.
#[tauri::command]
pub async fn set_database_aside(app: tauri::AppHandle, library: State<'_, Library>) -> Answer<()> {
    let broken = matches!(library.store.lock().as_deref(), Ok(Err("corrupted")));
    if !broken {
        return Err("invalid");
    }
    let dir = crate::data_dir(&app).map_err(|_| "database")?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    for suffix in ["", "-wal", "-shm"] {
        let file = dir.join(format!("omnivia.sqlite{suffix}"));
        if file.exists() {
            let aside = dir.join(format!("omnivia.endommagee-{stamp}.sqlite{suffix}"));
            std::fs::rename(&file, aside).map_err(|_| "file_io")?;
        }
    }
    crate::log::write("base endommagée mise de côté");
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub async fn start_analysis(library: State<'_, Library>) -> Answer<()> {
    library.indexer.as_ref().ok_or("database")?.rescan();
    Ok(())
}

#[tauri::command]
pub async fn cancel_analysis(library: State<'_, Library>) -> Answer<()> {
    library.indexer.as_ref().ok_or("database")?.cancel();
    Ok(())
}

/// `pages` : nombre de pages de fichiers déjà demandées.
#[tauri::command]
pub async fn get_album(
    library: State<'_, Library>,
    folder: Option<i64>,
    pages: i64,
) -> Answer<Album> {
    let limit = pages.clamp(1, 1000) * PAGE;
    with_store(&library, |store| store.album(folder, 0, limit))
}

#[tauri::command]
pub async fn get_problems(library: State<'_, Library>) -> Answer<Vec<Problem>> {
    with_store(&library, |store| store.problems(100))
}
