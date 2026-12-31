//! Bibliothèque, fiche d’un média, couvertures, doublons et actions sur les
//! fichiers. La page ne désigne les fichiers que par leur identifiant (SEC-02).

use std::path::Path;

use omnivia_core::media::Media;
use omnivia_indexer::ops;
use omnivia_media::{Fields, FileMetadata};
use omnivia_store::{
    Annotation, Decision, Detail, DuplicateGroup, Entries, Order, Page, Slide, Store,
};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::{log, Library};

/// Entrées affichées à chaque demande.
const PAGE: i64 = 120;
/// Tuiles de l’accueil : de quoi en écarter quelques-unes sans image.
const MOSAIC: i64 = 40;

pub(crate) type Answer<T> = Result<T, &'static str>;

/// Les actions lisent parfois de gros fichiers : elles s’exécutent hors du fil
/// de l’interface, avec leur propre connexion.
pub(crate) async fn work<T: Send + 'static>(
    app: AppHandle,
    action: impl FnOnce(&Store, &Path) -> ops::Result<T> + Send + 'static,
) -> Answer<T> {
    tauri::async_runtime::spawn_blocking(move || {
        let library = app.state::<Library>();
        let database = library.database.as_ref().ok_or("database")?;
        let store = Store::connect(database).map_err(|e| e.code())?;
        let data = database.parent().ok_or("database")?;
        action(&store, data).map_err(|error| {
            log::write(&format!("action refusée : {}", error.code()));
            error.code()
        })
    })
    .await
    .map_err(|_| "database")?
}

/// Le lecteur lâche le fichier avant qu’on le modifie.
pub(crate) async fn release(app: &AppHandle, id: i64) {
    let app = app.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || {
        app.state::<crate::player::Handle>().release(id);
    })
    .await;
}

/// Envoi à la Corbeille de Windows. Ailleurs, refus : rien n’est jamais
/// supprimé définitivement.
pub(crate) fn trash(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        omnivia_platform::recycle::recycle(path).map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        // Seulement pour les essais, dans un programme de développement.
        match std::env::var_os("OMNIVIA_TEST_TRASH").filter(|_| cfg!(debug_assertions)) {
            Some(dir) => std::fs::rename(
                path,
                Path::new(&dir).join(path.file_name().unwrap_or_default()),
            )
            .map_err(|e| e.to_string()),
            None => Err("la Corbeille n’est gérée que sous Windows".into()),
        }
    }
}

#[tauri::command]
pub async fn get_library(app: AppHandle, media: String, pages: i64) -> Answer<Page> {
    let limit = pages.clamp(1, 1000) * PAGE;
    work(app, move |store, _| {
        Ok(store.library(Media::parse(&media), 0, limit)?)
    })
    .await
}

fn kind(media: Option<String>) -> Option<Media> {
    media.as_deref().map(Media::parse)
}

fn entries(pages: usize) -> usize {
    pages.clamp(1, 1000) * PAGE as usize
}

/// Quelques fichiers au hasard pour l’accueil : identifiant et modification.
#[tauri::command]
pub async fn get_mosaic(app: AppHandle, media: String) -> Answer<Vec<(i64, i64)>> {
    work(app, move |store, _| {
        Ok(store.mosaic(Media::parse(&media), MOSAIC)?)
    })
    .await
}

#[tauri::command]
pub async fn search(
    app: AppHandle,
    query: String,
    media: Option<String>,
    pages: usize,
) -> Answer<Entries> {
    work(app, move |store, _| {
        Ok(store.search(&query, kind(media), entries(pages))?)
    })
    .await
}

#[tauri::command]
pub async fn get_favorites(app: AppHandle, media: Option<String>, pages: usize) -> Answer<Entries> {
    work(app, move |store, _| {
        Ok(store.favorites(kind(media), entries(pages))?)
    })
    .await
}

#[tauri::command]
pub async fn get_favorite(app: AppHandle, id: i64) -> Answer<bool> {
    work(app, move |store, _| Ok(store.is_favorite(id)?)).await
}

#[tauri::command]
pub async fn set_favorite(app: AppHandle, id: i64, on: bool) -> Answer<()> {
    let handle = app.clone();
    work(app, move |store, _| {
        store.set_favorite(id, on)?;
        // « Favoris uniquement » suit aussitôt le changement.
        let player = handle.state::<crate::player::Handle>();
        let _ = player.ask(move |c| c.set_favorite(id, on));
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn get_recents(app: AppHandle, media: Option<String>) -> Answer<Entries> {
    work(app, move |store, _| Ok(store.recents(kind(media))?)).await
}

#[tauri::command]
pub async fn mark_opened(app: AppHandle, id: i64) -> Answer<()> {
    work(app, move |store, _| Ok(store.mark_opened(id)?)).await
}

/// Une vue de plus pour cette vidéo.
#[tauri::command]
pub async fn mark_played(app: AppHandle, id: i64) -> Answer<()> {
    work(app, move |store, _| Ok(store.mark_played(id)?)).await
}

/// Vues et favoris de ces fichiers, dans le même ordre.
#[tauri::command]
pub async fn get_facts(app: AppHandle, ids: Vec<i64>) -> Answer<Vec<omnivia_core::queue::Fact>> {
    work(app, move |store, _| Ok(store.facts(&ids)?)).await
}

#[tauri::command]
pub async fn clear_recents(app: AppHandle) -> Answer<()> {
    work(app, move |store, _| Ok(store.clear_recents()?)).await
}

#[derive(Serialize)]
pub struct MediaInfo {
    detail: Detail,
    favorite: bool,
    /// Ce que le fichier contient réellement.
    file: FileMetadata,
    /// Pourquoi la lecture du fichier a échoué, le cas échéant.
    file_error: Option<&'static str>,
    /// Le fichier est à la racine de son emplacement, et ce dossier racine.
    at_root: bool,
    root_path: String,
}

#[tauri::command]
pub async fn get_media(app: AppHandle, id: i64) -> Answer<MediaInfo> {
    work(app, move |store, _| {
        let detail = store.detail(id)?;
        // Un fichier « en ligne uniquement » n’est jamais ouvert.
        let read = if detail.state == "online" {
            Ok(FileMetadata::default())
        } else {
            omnivia_media::read(&detail.path)
        };
        let file_error = read.as_ref().err().map(omnivia_media::Error::code);
        let folder = store.file(id)?.folder;
        let root = store.root_folder(folder)?;
        Ok(MediaInfo {
            favorite: store.is_favorite(id)?,
            at_root: folder == root,
            // Sans barre finale à l’affichage.
            root_path: store
                .folder_path(root)?
                .components()
                .collect::<std::path::PathBuf>()
                .to_string_lossy()
                .into_owned(),
            detail,
            file: read.unwrap_or_default(),
            file_error,
        })
    })
    .await
}

#[tauri::command]
pub async fn save_annotation(app: AppHandle, id: i64, annotation: Annotation) -> Answer<()> {
    work(app, move |store, _| {
        Ok(store.set_annotation(id, &annotation)?)
    })
    .await
}

/// Modifie le fichier ; renvoie les avertissements à montrer.
#[tauri::command]
pub async fn write_metadata(app: AppHandle, id: i64, changes: Fields) -> Answer<Vec<&'static str>> {
    release(&app, id).await;
    work(app, move |store, data| {
        let written = ops::write_metadata(store, id, &changes, &data.join("sauvegardes"))?;
        Ok(written.warnings)
    })
    .await
}

#[tauri::command]
pub async fn rename_file(app: AppHandle, id: i64, name: String) -> Answer<()> {
    release(&app, id).await;
    work(app, move |store, _| ops::rename(store, id, &name)).await
}

#[tauri::command]
pub async fn set_cover(app: AppHandle, folder: i64, file: Option<i64>) -> Answer<()> {
    work(app, move |store, _| Ok(store.set_cover(folder, file)?)).await
}

#[tauri::command]
pub async fn get_duplicates(
    app: AppHandle,
    decision: Option<Decision>,
) -> Answer<Vec<DuplicateGroup>> {
    work(app, move |store, _| Ok(store.duplicates(decision, 200)?)).await
}

#[tauri::command]
pub async fn set_decision(app: AppHandle, id: i64, decision: Option<Decision>) -> Answer<()> {
    work(app, move |store, _| Ok(store.set_decision(id, decision)?)).await
}

#[tauri::command]
pub async fn trash_location(app: AppHandle, id: i64) -> Answer<()> {
    release(&app, id).await;
    work(app, move |store, _| ops::trash_location(store, id, &trash)).await
}

#[tauri::command]
pub async fn trash_everywhere(app: AppHandle, id: i64, expected: usize) -> Answer<usize> {
    release(&app, id).await;
    work(app, move |store, _| {
        ops::trash_everywhere(store, id, expected, &trash)
    })
    .await
}

#[tauri::command]
pub async fn get_slides(
    app: AppHandle,
    folder: i64,
    recursive: bool,
    order: Order,
) -> Answer<Vec<Slide>> {
    work(app, move |store, _| {
        Ok(store.slides(folder, recursive, order)?)
    })
    .await
}

#[tauri::command]
pub async fn get_position(app: AppHandle, id: i64) -> Answer<i64> {
    work(app, move |store, _| Ok(store.position(id)?)).await
}

#[tauri::command]
pub async fn set_position(app: AppHandle, id: i64, position: i64, duration: i64) -> Answer<()> {
    work(app, move |store, _| {
        Ok(store.set_position(id, position, duration)?)
    })
    .await
}

/// Fait choisir par Windows l’application qui lira la vidéo : celle par défaut
/// peut être Omnivia.
#[tauri::command]
pub async fn open_external(app: AppHandle, id: i64) -> Answer<()> {
    let opened = app.state::<crate::opened::Opened>().inner().clone();
    work(app, move |store, _| {
        let record = opened
            .file(store, id)
            .map_err(|_| omnivia_store::Error::NotFound)?;
        // Seule une vidéo est confiée au système (un SVG pourrait s’exécuter ailleurs).
        if record.media != omnivia_core::media::Media::Video {
            return Err(omnivia_media::Error::Unsupported.into());
        }
        #[cfg(windows)]
        {
            omnivia_platform::open::with_choice(&record.path)
                .map_err(|_| omnivia_media::Error::Unsupported)?;
            Ok(())
        }
        #[cfg(not(windows))]
        {
            let _ = record;
            Err(omnivia_media::Error::Unsupported.into())
        }
    })
    .await
}

/// Le plein écran de la page ne suffit pas : c’est la fenêtre qui s’agrandit.
#[tauri::command]
pub fn set_fullscreen(window: tauri::Window, on: bool) -> Answer<()> {
    window.set_fullscreen(on).map_err(|_| "unsupported")
}
