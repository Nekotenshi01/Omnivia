//! Essai de la continuité en arrière-plan, pour les programmes de développement
//! seulement : lance la lecture, ferme la fenêtre, puis note ce qui se passe.
//! `OMNIVIA_SELFTEST` donne le fichier de rapport.

use std::time::Duration;

use omnivia_store::Store;
use tauri::{AppHandle, Manager};

use crate::player::{tracks, Handle};
use crate::Library;

pub fn start(app: &AppHandle) {
    let Some(report) = std::env::var_os("OMNIVIA_SELFTEST") else {
        return;
    };
    let play = std::env::var_os("OMNIVIA_SELFTEST_IDLE").is_none();
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(2));
        if play {
            let database = app.state::<Library>().database.clone();
            let store = database.and_then(|file| Store::connect(&file).ok());
            for _ in 0..100 {
                let songs = store.as_ref().and_then(|s| s.songs().ok());
                if let Some(songs) = songs.filter(|s| !s.is_empty()) {
                    let list = tracks(songs);
                    app.state::<Handle>()
                        .ask(move |c| c.play_tracks(list, 0, None));
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        let before = app.state::<Handle>().snapshot();
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.close();
        }
        // Sans musique, l’application doit se fermer seule avant la fin de l’attente.
        std::thread::sleep(Duration::from_secs(5));
        let after = app.state::<Handle>().snapshot();
        let text = serde_json::json!({
            "window_closed": app.get_webview_window("main").is_none(),
            "state": after.state,
            "index_before": before.index,
            "index_after": after.index,
        });
        let _ = std::fs::write(report, text.to_string());
        app.exit(0);
    });
}
