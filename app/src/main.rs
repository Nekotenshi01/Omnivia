// Pas de console à côté de la fenêtre (WIN-14).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod log;

use std::path::PathBuf;
use std::sync::Mutex;

use omnivia_indexer::Indexer;
use omnivia_store::{Origin, Store};
use tauri::Manager;

/// Base ouverte, ou code de la raison pour laquelle elle ne l’est pas.
pub struct Library {
    pub store: Mutex<Result<Store, &'static str>>,
    /// Absent si la base ne s’ouvre pas.
    pub indexer: Option<Indexer>,
}

/// Dossier des données de l’application, hors du dossier d’installation (DSK-01).
/// `OMNIVIA_DATA_DIR` le redirige, pour les essais.
fn data_dir(app: &tauri::App) -> tauri::Result<PathBuf> {
    match std::env::var_os("OMNIVIA_DATA_DIR") {
        Some(dir) => Ok(dir.into()),
        None => app.path().app_local_data_dir(),
    }
}

fn open_library(app: &tauri::App) -> Result<Store, &'static str> {
    let dir = data_dir(app).map_err(|_| "database")?;
    std::fs::create_dir_all(&dir).map_err(|_| "database")?;
    log::init(&dir);
    log::write(concat!("démarrage ", env!("CARGO_PKG_VERSION")));
    let store = Store::open(&dir.join("omnivia.sqlite")).map_err(|error| {
        log::write(&format!("ouverture de la base : {error}"));
        error.code()
    })?;
    // Dossiers Images, Vidéos et Musique, même redirigés (OneDrive par exemple).
    let paths = app.path();
    for (origin, path) in [
        (Origin::Pictures, paths.picture_dir()),
        (Origin::Videos, paths.video_dir()),
        (Origin::Music, paths.audio_dir()),
    ] {
        if let Ok(path) = path {
            if let Err(error) = store.ensure_known_root(origin, &path) {
                log::write(&format!("dossier Windows non enregistré : {error}"));
            }
        }
    }
    Ok(store)
}

/// Ouvre la base puis lance l’analyse en arrière-plan.
fn library(app: &tauri::App) -> Library {
    let store = open_library(app);
    let indexer = store.as_ref().ok().and_then(|_| {
        let dir = data_dir(app).ok()?;
        Indexer::start(&dir.join("omnivia.sqlite"))
            .map_err(|error| log::write(&format!("analyse non démarrée : {error}")))
            .ok()
    });
    Library {
        store: Mutex::new(store),
        indexer,
    }
}

fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        // Deux instances se disputeraient la base (DSK-06). À déclarer en premier.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            app.manage(library(app));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::save_settings,
            commands::add_root,
            commands::set_root_enabled,
            commands::remove_root,
            commands::add_folder_exclusion,
            commands::add_exclusion,
            commands::remove_exclusion,
            commands::get_index,
            commands::start_analysis,
            commands::cancel_analysis,
            commands::get_album,
            commands::get_problems,
        ])
        .run(tauri::generate_context!())
}

fn main() {
    if let Err(error) = run() {
        log::write(&format!("arrêt sur erreur : {error}"));
        eprintln!("Omnivia n’a pas pu démarrer : {error}");
        std::process::exit(1);
    }
}
