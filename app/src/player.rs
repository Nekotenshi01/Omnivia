//! Le lecteur vit dans son propre fil, hors de la fenêtre : la fermer ne
//! l’interrompt pas. Icône de notification, commandes de la page et préférences.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, sync_channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use omnivia_core::queue::{Repeat, Shuffle};
use omnivia_core::settings::Language;
use omnivia_player::{system, Command, Controller, Converter, Snapshot, State, Track};
use omnivia_store::{Song, Store};
use serde::{Deserialize, Serialize};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, WebviewWindowBuilder, Wry};

use crate::{log, Library};

/// Fréquence du suivi : fin de piste, erreurs, menu.
const TICK: Duration = Duration::from_millis(250);

type Job = Box<dyn FnOnce(&mut Controller) + Send>;

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Prefs {
    volume: f64,
    #[serde(deserialize_with = "order")]
    shuffle: Shuffle,
    repeat: Repeat,
}

/// La version 1 n’enregistrait que « aléatoire : oui ou non ».
fn order<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Shuffle, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Written {
        Old(bool),
        New(Shuffle),
    }
    Ok(match Written::deserialize(from)? {
        Written::Old(true) => Shuffle::Random,
        Written::Old(false) => Shuffle::Off,
        Written::New(shuffle) => shuffle,
    })
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            volume: 1.0,
            shuffle: Shuffle::Off,
            repeat: Repeat::Off,
        }
    }
}

pub struct Handle {
    jobs: Sender<Job>,
    snapshot: Arc<Mutex<Snapshot>>,
}

impl Handle {
    pub fn snapshot(&self) -> Snapshot {
        self.snapshot.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Exécute `action` sur le fil du lecteur et attend sa réponse.
    pub fn ask<T: Send + 'static>(
        &self,
        action: impl FnOnce(&mut Controller) -> T + Send + 'static,
    ) -> Option<T> {
        let (reply, answer) = sync_channel(1);
        let published = Arc::clone(&self.snapshot);
        self.jobs
            .send(Box::new(move |controller| {
                let result = action(controller);
                if let Ok(mut snapshot) = published.lock() {
                    *snapshot = controller.snapshot();
                }
                let _ = reply.send(result);
            }))
            .ok()?;
        answer.recv_timeout(Duration::from_secs(60)).ok()
    }

    /// Sans attendre : menu de l’icône et boutons multimédias.
    fn send(&self, command: Command) {
        let _ = self.jobs.send(Box::new(move |c| apply(c, command)));
    }

    /// Libère le fichier s’il est en cours de lecture, avant de le modifier.
    pub fn release(&self, file: i64) {
        self.ask(move |c| {
            if c.snapshot().track.is_some_and(|t| t.id == file) {
                c.stop();
            }
        });
    }
}

fn apply(controller: &mut Controller, command: Command) {
    match command {
        Command::Play => controller.play(),
        Command::Pause => controller.pause(),
        Command::Stop => controller.stop(),
        Command::Next => controller.next(),
        Command::Previous => controller.previous(),
    }
}

pub fn tracks(songs: Vec<Song>) -> Vec<Track> {
    songs
        .into_iter()
        .map(|s| Track {
            id: s.id,
            path: s.path,
            modified: s.modified,
            title: s.title,
            artist: s.artist,
            album: s.album,
            duration_ms: s.duration_ms,
        })
        .collect()
}

/// FFmpeg livré à côté du programme. `OMNIVIA_FFMPEG` sert aux essais.
pub fn ffmpeg() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("OMNIVIA_FFMPEG").filter(|_| cfg!(debug_assertions)) {
        return Some(path.into());
    }
    let name = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    Some(std::env::current_exe().ok()?.parent()?.join(name))
}

struct Tray {
    title: MenuItem<Wry>,
    labels: [MenuItem<Wry>; 6],
}

const IDS: [&str; 6] = ["toggle", "previous", "next", "stop", "show", "quit"];

fn texts(english: bool) -> [&'static str; 6] {
    if english {
        [
            "Play / Pause",
            "Previous track",
            "Next track",
            "Stop",
            "Open Omnivia",
            "Quit Omnivia",
        ]
    } else {
        [
            "Lecture / Pause",
            "Piste précédente",
            "Piste suivante",
            "Arrêter",
            "Ouvrir Omnivia",
            "Quitter Omnivia",
        ]
    }
}

fn tray(app: &AppHandle) -> tauri::Result<Tray> {
    let title = MenuItem::with_id(app, "title", "Omnivia", false, None::<&str>)?;
    let words = texts(false);
    let item = |i: usize| MenuItem::with_id(app, IDS[i], words[i], true, None::<&str>);
    let labels = [item(0)?, item(1)?, item(2)?, item(3)?, item(4)?, item(5)?];
    let separator = PredefinedMenuItem::separator(app)?;
    let second = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[
            &title, &separator, &labels[0], &labels[1], &labels[2], &labels[3], &second,
            &labels[4], &labels[5],
        ],
    )?;
    let mut builder = TrayIconBuilder::new()
        .tooltip("Omnivia")
        .menu(&menu)
        .on_menu_event(|app, event| {
            let player = app.state::<Handle>();
            match event.id.as_ref() {
                "toggle" => {
                    let _ = player.jobs.send(Box::new(|c| c.toggle()));
                }
                "previous" => player.send(Command::Previous),
                "next" => player.send(Command::Next),
                "stop" => player.send(Command::Stop),
                "show" => show_window(app),
                "quit" => app.exit(0),
                _ => {}
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(Tray { title, labels })
}

/// Rouvre la fenêtre principale, recréée si elle a été fermée.
pub fn show_window(app: &AppHandle) {
    let app = app.clone();
    // Créer une fenêtre depuis le fil d’interface peut bloquer WebView2.
    std::thread::spawn(move || {
        let shown = if let Some(window) = app.get_webview_window("main") {
            window
                .unminimize()
                .and_then(|()| window.show())
                .and_then(|()| window.set_focus())
        } else if let Some(config) = app.config().app.windows.first() {
            WebviewWindowBuilder::from_config(&app, config)
                .and_then(WebviewWindowBuilder::build)
                .and_then(|window| window.set_focus())
        } else {
            Ok(())
        };
        if let Err(error) = shown {
            log::write(&format!("fenêtre : {error}"));
        }
    });
}

pub fn start(app: &AppHandle) -> Handle {
    let tray = tray(app)
        .map_err(|error| log::write(&format!("icône de notification : {error}")))
        .ok();
    let (jobs, inbox) = channel::<Job>();
    let snapshot = Arc::new(Mutex::new(Snapshot::default()));
    let (published, buttons) = (Arc::clone(&snapshot), jobs.clone());
    let database = app.state::<Library>().database.clone();
    std::thread::spawn(move || {
        let store = database
            .as_deref()
            .and_then(|file| Store::connect(file).ok());
        let cache = database
            .as_deref()
            .and_then(Path::parent)
            .map(|data| data.join("lecture"));
        let converter = ffmpeg()
            .zip(cache)
            .and_then(|(program, folder)| Converter::new(program, folder));
        if converter.is_none() {
            log::write("FFmpeg absent : seuls les formats du système seront lus");
        }
        let sink = Box::new(move |command| {
            let _ = buttons.send(Box::new(move |c: &mut Controller| apply(c, command)));
        });
        let Some(backend) = system(sink) else {
            log::write("lecteur audio indisponible");
            return;
        };
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        let mut controller = Controller::new(backend, converter, seed);
        let prefs: Prefs = store
            .as_ref()
            .and_then(|s| s.player_prefs().ok().flatten())
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default();
        controller.set_volume(prefs.volume);
        controller.set_shuffle(prefs.shuffle, Vec::new());
        controller.set_repeat(prefs.repeat);
        let mut shown = (None::<String>, false);
        let mut heard = None;
        let mut counted = false;
        loop {
            match inbox.recv_timeout(TICK) {
                Ok(job) => job(&mut controller),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            controller.tick();
            let now = controller.snapshot();
            // Une piste écoutée compte parmi les fichiers récents.
            let track = now.track.as_ref().map(|t| t.id);
            if now.state == State::Playing && track != heard {
                heard = track;
                if let Some((store, id)) = store.as_ref().zip(track) {
                    let _ = store.mark_opened(id);
                }
            }
            // Une écoute compte après trente secondes, ou la moitié d’une piste courte.
            let due = now.duration_ms > 0 && now.position_ms >= (now.duration_ms / 2).min(30_000);
            if due && !counted {
                if let Some((store, id)) = store.as_ref().zip(track) {
                    let _ = store.mark_played(id);
                }
            }
            counted = due;
            if let Some(tray) = &tray {
                let english = store
                    .as_ref()
                    .and_then(|s| s.settings().ok())
                    .is_some_and(|s| s.language == Language::En);
                let title = now.track.as_ref().filter(|_| now.state != State::Stopped);
                let title = title.map(|t| {
                    if t.artist.is_empty() {
                        t.title.clone()
                    } else {
                        format!("{} · {}", t.title, t.artist)
                    }
                });
                if (title.clone(), english) != shown {
                    let _ = tray.title.set_text(title.as_deref().unwrap_or("Omnivia"));
                    for (item, text) in tray.labels.iter().zip(texts(english)) {
                        let _ = item.set_text(text);
                    }
                    shown = (title, english);
                }
            }
            if let Ok(mut snapshot) = published.lock() {
                *snapshot = now;
            }
        }
    });
    Handle { jobs, snapshot }
}

/// Écoutes et favoris de la liste en cours, relus dans la base : l’ordre
/// d’écoute `shuffle` s’y fie.
pub fn reorder(store: &Store, player: &Handle, shuffle: Shuffle) -> Option<Snapshot> {
    let ids = player.ask(|c| c.tracks().iter().map(|t| t.id).collect::<Vec<_>>())?;
    let facts = store.facts(&ids).unwrap_or_default();
    player.ask(move |c| {
        c.set_shuffle(shuffle, facts);
        c.snapshot()
    })
}

/// Retient volume, aléatoire et répétition ; pour une playlist, les siens aussi.
pub fn remember(store: &Store, now: &Snapshot) {
    let prefs = Prefs {
        volume: now.volume,
        shuffle: now.shuffle,
        repeat: now.repeat,
    };
    if let Ok(json) = serde_json::to_string(&prefs) {
        if let Err(error) = store.set_player_prefs(&json) {
            log::write(&error.to_string());
        }
    }
    if let Some(playlist) = now.playlist {
        // La playlist peut avoir été supprimée pendant la lecture.
        let _ = store.set_playlist_modes(playlist, now.shuffle, now.repeat);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_de_la_version_1_reprises() {
        let old: Prefs =
            serde_json::from_str(r#"{"volume":0.4,"shuffle":true,"repeat":"all"}"#).expect("v1");
        assert_eq!(
            (old.volume, old.shuffle, old.repeat),
            (0.4, Shuffle::Random, Repeat::All)
        );
        let json = serde_json::to_string(&Prefs {
            shuffle: Shuffle::Favorites,
            ..Prefs::default()
        });
        let new: Prefs = serde_json::from_str(&json.expect("écriture")).expect("v2");
        assert_eq!(new.shuffle, Shuffle::Favorites);
    }
}
