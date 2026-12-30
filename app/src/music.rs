//! Commandes du lecteur et des playlists. La page ne désigne que des identifiants.

use omnivia_core::queue::Repeat;
use omnivia_player::{Snapshot, Track};
use omnivia_store::{Playlist, Song, Store};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::player::{remember, tracks, Handle};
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

fn songs_of(store: &Store, ids: &[i64]) -> Answer<Vec<Song>> {
    let mut songs = Vec::with_capacity(ids.len());
    for &id in ids {
        songs.extend(store.song(id).map_err(code)?);
    }
    Ok(songs)
}

/// Lit la liste donnée à partir de `start` ; sans liste, toute la musique.
#[tauri::command]
pub async fn play_songs(
    app: AppHandle,
    ids: Option<Vec<i64>>,
    start: usize,
    shuffle: Option<bool>,
) -> Answer<Snapshot> {
    work(app, move |store, player| {
        let songs = match ids {
            Some(ids) => songs_of(store, &ids)?,
            None => store.songs().map_err(code)?,
        };
        if songs.is_empty() {
            return Err("not_found");
        }
        let list = tracks(songs);
        let now = player
            .ask(move |c| {
                if let Some(shuffle) = shuffle {
                    c.set_shuffle(shuffle);
                }
                let start = start.min(list.len() - 1);
                c.play_tracks(list, start, None);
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
        let mut start = 0;
        for line in store.playlist_items(id).map_err(code)? {
            if Some(line.id) == item {
                start = songs.len();
            }
            if let Some(file) = line.file {
                songs.extend(store.song(file).map_err(code)?);
            }
        }
        if songs.is_empty() {
            return Err("not_found");
        }
        let queue = tracks(songs);
        player
            .ask(move |c| {
                c.set_repeat(repeat);
                c.set_shuffle(shuffle);
                let start = start.min(queue.len() - 1);
                c.play_tracks(queue, start, Some(id));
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

#[tauri::command]
pub async fn get_queue(app: AppHandle) -> Answer<Vec<Track>> {
    work(app, |_, player| {
        player.ask(|c| c.tracks().to_vec()).ok_or("player")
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
        let keep = matches!(action.as_str(), "volume" | "shuffle" | "repeat");
        let now = player
            .ask(move |c| {
                match action.as_str() {
                    "toggle" => c.toggle(),
                    "stop" => c.stop(),
                    "next" => c.next(),
                    "previous" => c.previous(),
                    "seek" => c.seek(number as i64),
                    "volume" => c.set_volume(number),
                    "shuffle" => c.set_shuffle(number > 0.0),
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
