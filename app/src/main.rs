// Pas de console à côté de la fenêtre (WIN-14).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod log;
mod music;
mod opened;
mod organize;
mod outbox;
mod player;
#[cfg(debug_assertions)]
mod selftest;
mod startup;
mod thumbs;
mod tools;

use std::path::PathBuf;
use std::sync::Mutex;

use omnivia_indexer::Indexer;
use omnivia_player::spectrum::Spectrum;
use omnivia_store::{Origin, Store};
use tauri::{Manager, RunEvent};

/// Base ouverte, ou code de la raison pour laquelle elle ne l’est pas.
pub struct Library {
    pub store: Mutex<Result<Store, &'static str>>,
    /// Absent si la base ne s’ouvre pas.
    pub indexer: Option<Indexer>,
    /// Chemin de la base ouverte, pour les connexions des actions et miniatures.
    pub database: Option<PathBuf>,
}

/// Dossier des données de l’application, hors du dossier d’installation (DSK-01).
/// `OMNIVIA_DATA_DIR` le redirige, pour les essais.
pub(crate) fn data_dir<M: Manager<tauri::Wry>>(app: &M) -> tauri::Result<PathBuf> {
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
    let database = store
        .as_ref()
        .ok()
        .and_then(|_| data_dir(app).ok())
        .map(|dir| dir.join("omnivia.sqlite"));
    let indexer = database.as_ref().and_then(|database| {
        Indexer::start(database)
            .map_err(|error| log::write(&format!("analyse non démarrée : {error}")))
            .ok()
    });
    Library {
        store: Mutex::new(store),
        indexer,
        database,
    }
}

fn run() -> tauri::Result<()> {
    let opened = opened::Opened::default();
    opened.receive(
        std::env::args_os().skip(1),
        &std::env::current_dir().unwrap_or_default(),
    );
    tauri::Builder::default()
        // Deux instances se disputeraient la base (DSK-06). À déclarer en premier.
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            opened::arrive(app, args, &cwd);
        }))
        // Avant la préparation : une autre instance peut déjà transmettre ses fichiers.
        .manage(opened)
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol("thumb", |context, request, responder| {
            context
                .app_handle()
                .state::<thumbs::Servers>()
                .thumbnail(request, responder);
        })
        .register_asynchronous_uri_scheme_protocol("media", |context, request, responder| {
            context
                .app_handle()
                .state::<thumbs::Servers>()
                .media(request, responder);
        })
        .setup(|app| {
            let library = library(app);
            app.manage(thumbs::Servers::start(
                library.database.clone(),
                app.state::<opened::Opened>().inner().clone(),
            ));
            let folder = library
                .database
                .as_deref()
                .and_then(std::path::Path::parent);
            let spectrum = player::ffmpeg()
                .zip(folder.map(|data| data.join("spectre")))
                .and_then(|(program, folder)| Spectrum::new(program, folder));
            app.manage(music::Levels(spectrum));
            app.manage(library);
            app.manage(tools::Workbench::default());
            app.manage(outbox::Shared::default());
            app.manage(outbox::Printing::default());
            let handle = player::start(app.handle());
            app.manage(handle);
            startup::open_window(app)?;
            #[cfg(debug_assertions)]
            selftest::start(app.handle());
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
            commands::set_database_aside,
            commands::cancel_analysis,
            commands::get_album,
            commands::get_problems,
            organize::get_library,
            organize::get_mosaic,
            thumbs::save_frame,
            startup::get_integration,
            startup::set_startup,
            startup::get_license,
            organize::search,
            organize::get_favorites,
            organize::get_favorite,
            organize::set_favorite,
            organize::get_recents,
            organize::mark_opened,
            organize::mark_played,
            organize::get_facts,
            organize::clear_recents,
            organize::get_media,
            organize::save_annotation,
            organize::write_metadata,
            organize::rename_file,
            organize::set_cover,
            organize::get_duplicates,
            organize::set_decision,
            organize::trash_location,
            organize::trash_everywhere,
            organize::get_slides,
            organize::get_position,
            organize::set_position,
            organize::open_external,
            organize::set_fullscreen,
            tools::edit_open,
            tools::edit_preview,
            tools::edit_save,
            tools::get_folders,
            tools::move_files,
            tools::remove_from_album,
            tools::hide_files,
            tools::trash_files,
            tools::pick_files,
            tools::import_files,
            outbox::share_info,
            outbox::share_files,
            outbox::get_printers,
            outbox::get_papers,
            outbox::printer_settings,
            outbox::print_layout,
            outbox::print_image,
            opened::take_opened,
            opened::open_default_apps,
            music::get_songs,
            music::play_songs,
            music::play_playlist,
            music::get_player,
            music::get_queue,
            music::player_command,
            music::enqueue,
            music::toggle_priority,
            music::get_levels,
            music::choose_artwork,
            music::remove_artwork,
            music::choose_playlist_cover,
            music::remove_playlist_cover,
            music::get_playlists,
            music::get_playlist,
            music::create_playlist,
            music::rename_playlist,
            music::delete_playlist,
            music::add_to_playlist,
            music::remove_from_playlist,
            music::move_in_playlist,
        ])
        .build(tauri::generate_context!())?
        .run(|app, event| {
            // Fenêtre fermée : rester dans la zone de notification si l’utilisateur l’a
            // choisi, ou tant que de la musique est chargée. « Quitter » fournit un
            // code et passe.
            if let RunEvent::ExitRequested {
                api, code: None, ..
            } = event
            {
                let playing = app
                    .try_state::<player::Handle>()
                    .is_some_and(|p| p.snapshot().state != omnivia_player::State::Stopped);
                if playing || startup::settings(app).keep_running {
                    api.prevent_exit();
                }
            }
        });
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        log::write(&format!("arrêt sur erreur : {error}"));
        eprintln!("Omnivia n’a pas pu démarrer : {error}");
        #[cfg(windows)]
        omnivia_platform::alert(
            "Omnivia",
            &format!(
                "Omnivia n’a pas pu démarrer. Vos fichiers ne sont pas concernés.\n\n\
                 Redémarrez l’ordinateur, puis réinstallez Omnivia si le problème continue.\n\n\
                 Détail : {error}"
            ),
        );
        std::process::exit(1);
    }
}
