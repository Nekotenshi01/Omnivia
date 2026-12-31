//! Commandes du lecteur et des playlists. La page ne désigne que des identifiants.

use omnivia_core::media::Media;
use omnivia_core::queue::{Repeat, Shuffle};
use omnivia_player::spectrum::Spectrum;
use omnivia_player::{Snapshot, Track, Waiting};
use omnivia_store::{Playlist, Song, Store};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::opened::Opened;
use crate::player::{remember, reorder, tracks, Handle};
use crate::{log, Library};

const PAGE: usize = 200;

type Answer<T> = Result<T, &'static str>;

async fn work<T: Send + 'static>(
    app: AppHandle,
    action: impl FnOnce(&Store, &Handle) -> Answer<T> + Send + 'static,
) -> Answer<T> {
    tauri::async_runtime::spawn_blocking(move || {
        let database = app.state::<Library>().database.clone().ok_or("database")?;
        let store = Store::connect(&database).map_err(|e| e.code())?;
        action(&store, &app.state::<Handle>())
    })
    .await
    .map_err(|_| "database")?
}

fn code(error: omnivia_store::Error) -> &'static str {
    log::write(&format!("musique : {error}"));
    error.code()
}

#[derive(Serialize)]
pub struct Songs {
    total: usize,
    items: Vec<Song>,
}

#[tauri::command]
pub async fn get_songs(app: AppHandle, pages: usize) -> Answer<Songs> {
    work(app, move |store, _| {
        let mut items = store.songs().map_err(code)?;
        let total = items.len();
        items.truncate(pages.clamp(1, 1000) * PAGE);
        Ok(Songs { total, items })
    })
    .await
}

/// Identifiant négatif : fichier ouvert depuis Windows, hors de la bibliothèque.
fn songs_of(store: &Store, opened: &Opened, ids: &[i64]) -> Answer<Vec<Song>> {
    let mut songs = Vec::with_capacity(ids.len());
    for &id in ids {
        songs.extend(if id < 0 {
            opened.song(id)
        } else {
            store.song(id).map_err(code)?
        });
    }
    Ok(songs)
}

fn facts_of(store: &Store, list: &[Track]) -> Answer<Vec<omnivia_core::queue::Fact>> {
    let ids: Vec<i64> = list.iter().map(|t| t.id).collect();
    store.facts(&ids).map_err(code)
}

/// Lit la liste donnée à partir de `start`, ou selon l’ordre d’écoute ; sans
/// liste, toute la musique.
#[tauri::command]
pub async fn play_songs(
    app: AppHandle,
    ids: Option<Vec<i64>>,
    start: Option<usize>,
    shuffle: Option<Shuffle>,
) -> Answer<Snapshot> {
    let opened = app.state::<Opened>().inner().clone();
    work(app, move |store, player| {
        let songs = match ids {
            Some(ids) => songs_of(store, &opened, &ids)?,
            None => store.songs().map_err(code)?,
        };
        if songs.is_empty() {
            return Err("not_found");
        }
        let list = tracks(songs);
        let facts = facts_of(store, &list)?;
        let now = player
            .ask(move |c| {
                let shuffle = shuffle.unwrap_or(c.snapshot().shuffle);
                let start = start.map(|start| start.min(list.len() - 1));
                c.play_list(list, start, None, shuffle, facts);
                c.snapshot()
            })
            .ok_or("player")?;
        remember(store, &now);
        Ok(now)
    })
    .await
}

/// Lit une playlist avec ses préférences, à partir de la ligne `item`.
#[tauri::command]
pub async fn play_playlist(app: AppHandle, id: i64, item: Option<i64>) -> Answer<Snapshot> {
    work(app, move |store, player| {
        let playlists = store.playlists().map_err(code)?;
        let list = playlists.iter().find(|p| p.id == id).ok_or("not_found")?;
        let (shuffle, repeat) = (list.shuffle, list.repeat);
        let mut songs = Vec::new();
        let mut start = None;
        for line in store.playlist_items(id).map_err(code)? {
            if Some(line.id) == item {
                start = Some(songs.len());
            }
            if let Some(file) = line.file {
                songs.extend(store.song(file).map_err(code)?);
            }
        }
        if songs.is_empty() {
            return Err("not_found");
        }
        let queue = tracks(songs);
        let facts = facts_of(store, &queue)?;
        player
            .ask(move |c| {
                c.set_repeat(repeat);
                let start = start.map(|start| start.min(queue.len() - 1));
                c.play_list(queue, start, Some(id), shuffle, facts);
                c.snapshot()
            })
            .ok_or("player")
    })
    .await
}

#[tauri::command]
pub async fn get_player(app: AppHandle) -> Answer<Snapshot> {
    Ok(app.state::<Handle>().snapshot())
}

/// La liste en cours, et la file d’attente qui passe avant sa suite.
#[derive(Serialize)]
pub struct Queue {
    tracks: Vec<Track>,
    waiting: Vec<Waiting>,
}

#[tauri::command]
pub async fn get_queue(app: AppHandle) -> Answer<Queue> {
    work(app, |_, player| {
        player
            .ask(|c| Queue {
                tracks: c.tracks().to_vec(),
                waiting: c.waiting().to_vec(),
            })
            .ok_or("player")
    })
    .await
}

#[tauri::command]
pub async fn player_command(
    app: AppHandle,
    action: String,
    value: Option<f64>,
) -> Answer<Snapshot> {
    work(app, move |store, player| {
        let number = value.unwrap_or(0.0);
        let index = number.max(0.0) as usize;
        let keep = matches!(action.as_str(), "volume" | "repeat");
        if action == "shuffle" {
            let order = match index {
                1 => Shuffle::Random,
                2 => Shuffle::Least,
                3 => Shuffle::Favorites,
                _ => Shuffle::Off,
            };
            let now = reorder(store, player, order).ok_or("player")?;
            remember(store, &now);
            return Ok(now);
        }
        let now = player
            .ask(move |c| {
                match action.as_str() {
                    "toggle" => c.toggle(),
                    "stop" => c.stop(),
                    "next" => c.next(),
                    "previous" => c.previous(),
                    "seek" => c.seek(number as i64),
                    "volume" => c.set_volume(number),
                    "play" => c.play(),
                    "pause" => c.pause(),
                    "play_waiting" => c.play_waiting(index),
                    "dequeue" => c.dequeue(index),
                    "clear_waiting" => c.clear_waiting(),
                    "repeat" => c.set_repeat(match index {
                        1 => Repeat::All,
                        2 => Repeat::One,
                        _ => Repeat::Off,
                    }),
                    "select" => c.select(index),
                    "remove" => c.remove(index),
                    _ => {}
                }
                c.snapshot()
            })
            .ok_or("player")?;
        if keep {
            remember(store, &now);
        }
        Ok(now)
    })
    .await
}

#[tauri::command]
pub async fn get_playlists(app: AppHandle) -> Answer<Vec<Playlist>> {
    work(app, |store, _| store.playlists().map_err(code)).await
}

#[tauri::command]
pub async fn create_playlist(app: AppHandle, name: String) -> Answer<i64> {
    work(app, move |store, _| {
        store.create_playlist(&name).map_err(code)
    })
    .await
}

#[tauri::command]
pub async fn rename_playlist(app: AppHandle, id: i64, name: String) -> Answer<()> {
    work(app, move |store, _| {
        store.rename_playlist(id, &name).map_err(code)
    })
    .await
}

#[tauri::command]
pub async fn delete_playlist(app: AppHandle, id: i64) -> Answer<()> {
    work(app, move |store, _| store.delete_playlist(id).map_err(code)).await
}

#[tauri::command]
pub async fn add_to_playlist(app: AppHandle, id: i64, files: Vec<i64>) -> Answer<()> {
    work(app, move |store, _| {
        store.add_to_playlist(id, &files).map_err(code)
    })
    .await
}

#[tauri::command]
pub async fn remove_from_playlist(app: AppHandle, item: i64) -> Answer<()> {
    work(app, move |store, _| {
        store.remove_from_playlist(item).map_err(code)
    })
    .await
}

#[tauri::command]
pub async fn move_in_playlist(app: AppHandle, item: i64, down: bool) -> Answer<()> {
    work(app, move |store, _| {
        store.move_in_playlist(item, down).map_err(code)
    })
    .await
}

#[derive(Serialize)]
pub struct Line {
    id: i64,
    name: String,
    /// Absent si le fichier n’est plus disponible.
    song: Option<Song>,
}

#[tauri::command]
pub async fn get_playlist(app: AppHandle, id: i64) -> Answer<Vec<Line>> {
    work(app, move |store, _| {
        let mut lines = Vec::new();
        for item in store.playlist_items(id).map_err(code)? {
            let song = match item.file {
                Some(file) => store.song(file).map_err(code)?,
                None => None,
            };
            lines.push(Line {
                id: item.id,
                name: item.name,
                song,
            });
        }
        Ok(lines)
    })
    .await
}

/// Met des pistes à la fin de la file d’attente.
#[tauri::command]
pub async fn enqueue(app: AppHandle, ids: Vec<i64>) -> Answer<Snapshot> {
    let opened = app.state::<Opened>().inner().clone();
    work(app, move |store, player| {
        let songs = songs_of(store, &opened, &ids)?;
        if songs.is_empty() {
            return Err("not_found");
        }
        let list = tracks(songs);
        player
            .ask(move |c| {
                c.enqueue(list);
                c.snapshot()
            })
            .ok_or("player")
    })
    .await
}

/// Rend une piste prioritaire, ou annule sa priorité.
#[tauri::command]
pub async fn toggle_priority(app: AppHandle, id: i64) -> Answer<Snapshot> {
    let opened = app.state::<Opened>().inner().clone();
    work(app, move |store, player| {
        let track = tracks(songs_of(store, &opened, &[id])?)
            .pop()
            .ok_or("not_found")?;
        player
            .ask(move |c| {
                c.toggle_priority(track);
                c.snapshot()
            })
            .ok_or("player")
    })
    .await
}

/// Calcul du spectre ; absent sans FFmpeg.
pub struct Levels(pub Option<Spectrum>);

/// Niveaux sonores d’un extrait, pour le spectre affiché.
#[tauri::command]
pub async fn get_levels(app: AppHandle, id: i64, from: u64) -> Answer<tauri::ipc::Response> {
    let handle = app.clone();
    work(app, move |store, _| {
        let levels = handle.state::<Levels>();
        let spectrum = levels.0.as_ref().ok_or("unsupported")?;
        let record = handle.state::<Opened>().file(store, id)?;
        if record.media == Media::Image || record.state != "present" {
            return Err("unsupported");
        }
        // Fichier momentanément indisponible : l’interface réessaiera.
        std::fs::File::open(&record.path).map_err(|_| "file_io")?;
        spectrum
            .levels(&record.path, from)
            .map_err(|_| "unsupported")
    })
    .await
    .map(tauri::ipc::Response::new)
}

/// Fait choisir une image et la réduit ; `None` si l’utilisateur renonce.
async fn pick_cover(app: &AppHandle) -> Answer<Option<Vec<u8>>> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::tools::choose_image(&app)
            .map(|path| {
                omnivia_media::thumbnail(&path, 1024).map_err(|error| {
                    log::write(&format!("pochette refusée : {error}"));
                    "bad_image"
                })
            })
            .transpose()
    })
    .await
    .map_err(|_| "database")?
}

/// Pochette d’une musique ou d’une vidéo, gardée dans Omnivia : le fichier n’est
/// pas modifié. Renvoie faux si l’utilisateur renonce.
#[tauri::command]
pub async fn choose_artwork(app: AppHandle, id: i64) -> Answer<bool> {
    let Some(image) = pick_cover(&app).await? else {
        return Ok(false);
    };
    work(app, move |store, _| {
        store.set_artwork(id, Some(&image)).map_err(code)?;
        Ok(true)
    })
    .await
}

#[tauri::command]
pub async fn remove_artwork(app: AppHandle, id: i64) -> Answer<()> {
    work(app, move |store, _| {
        store.set_artwork(id, None).map_err(code)
    })
    .await
}

#[tauri::command]
pub async fn choose_playlist_cover(app: AppHandle, id: i64) -> Answer<bool> {
    let Some(image) = pick_cover(&app).await? else {
        return Ok(false);
    };
    work(app, move |store, _| {
        store.set_playlist_cover(id, Some(&image)).map_err(code)?;
        Ok(true)
    })
    .await
}

#[tauri::command]
pub async fn remove_playlist_cover(app: AppHandle, id: i64) -> Answer<()> {
    work(app, move |store, _| {
        store.set_playlist_cover(id, None).map_err(code)
    })
    .await
}
