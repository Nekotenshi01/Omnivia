use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use omnivia_platform::{audio::Player, print, recycle, share, thumbs};
use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, RunEvent, State, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

#[derive(Default)]
struct Shared {
    /// Fichier choisi dans la boîte de dialogue. La page ne fournit jamais de chemin (SEC-02).
    selected: Mutex<Option<PathBuf>>,
    player: Mutex<Option<Player>>,
    has_music: AtomicBool,
    share_token: Mutex<Option<i64>>,
}

#[derive(Serialize)]
struct Selected {
    name: String,
    path: String,
    thumbnail: bool,
}

#[derive(Serialize)]
struct Audio {
    playing: bool,
    position: f64,
}

type Answer<T> = Result<T, String>;

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn selected(state: &Shared) -> Answer<PathBuf> {
    state
        .selected
        .lock()
        .map_err(text)?
        .clone()
        .ok_or_else(|| "Choisissez d’abord un fichier.".into())
}

#[tauri::command]
async fn choose_file(app: AppHandle, state: State<'_, Shared>) -> Answer<Option<Selected>> {
    let Some(file) = app.dialog().file().blocking_pick_file() else {
        return Ok(None);
    };
    let path = file.into_path().map_err(text)?;
    app.asset_protocol_scope().allow_file(&path).map_err(text)?;
    let info = Selected {
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        path: path.to_string_lossy().into_owned(),
        thumbnail: thumbs::has_thumbnail(&path).map_err(text)?,
    };
    *state.selected.lock().map_err(text)? = Some(path);
    Ok(Some(info))
}

fn play(state: &Shared, path: &std::path::Path) -> Answer<()> {
    let mut slot = state.player.lock().map_err(text)?;
    if slot.is_none() {
        *slot = Some(Player::new().map_err(text)?);
    }
    if let Some(player) = slot.as_ref() {
        player.play_file(path).map_err(text)?;
        state.has_music.store(true, Ordering::Relaxed);
    }
    Ok(())
}

fn toggle(state: &Shared) -> Answer<()> {
    match state.player.lock().map_err(text)?.as_ref() {
        Some(player) => player.toggle().map_err(text),
        None => Ok(()),
    }
}

fn audio(state: &Shared) -> Answer<Audio> {
    Ok(match state.player.lock().map_err(text)?.as_ref() {
        Some(player) => Audio {
            playing: player.is_playing().map_err(text)?,
            position: player.position_secs().map_err(text)?,
        },
        None => Audio {
            playing: false,
            position: 0.0,
        },
    })
}

#[tauri::command]
async fn audio_play(state: State<'_, Shared>) -> Answer<()> {
    play(&state, &selected(&state)?)
}

#[tauri::command]
async fn audio_toggle(state: State<'_, Shared>) -> Answer<()> {
    toggle(&state)
}

#[tauri::command]
async fn audio_status(state: State<'_, Shared>) -> Answer<Audio> {
    audio(&state)
}

#[tauri::command]
async fn recycle_selected(state: State<'_, Shared>) -> Answer<()> {
    recycle::recycle(&selected(&state)?).map_err(text)?;
    *state.selected.lock().map_err(text)? = None;
    Ok(())
}

#[tauri::command]
async fn print_selected(state: State<'_, Shared>) -> Answer<()> {
    print::print_image(&selected(&state)?).map_err(|e| match e {
        omnivia_platform::Error::NotFound => {
            "Choisissez une image (JPEG, PNG, BMP, GIF, TIFF).".into()
        }
        other => text(other),
    })
}

#[tauri::command]
async fn share_selected(app: AppHandle, state: State<'_, Shared>) -> Answer<()> {
    let item = share::storage_item(&selected(&state)?).map_err(text)?;
    let window = app
        .get_webview_window("main")
        .ok_or("Fenêtre introuvable.")?;
    let hwnd = window.hwnd().map_err(text)?.0 as isize;
    let handle = app.clone();
    // La feuille de partage doit être ouverte depuis le fil de la fenêtre.
    app.run_on_main_thread(move || {
        let state = handle.state::<Shared>();
        let Ok(mut token) = state.share_token.lock() else {
            return;
        };
        match share::show(hwnd, vec![item], *token) {
            Ok(new) => *token = Some(new),
            Err(error) => eprintln!("Partage impossible : {error}"),
        }
    })
    .map_err(text)
}

/// Chemin du rapport quand l’application est lancée avec `--selftest <fichier>`.
fn selftest_path() -> Option<PathBuf> {
    let mut args = std::env::args_os().skip_while(|a| a != "--selftest");
    args.nth(1).map(PathBuf::from)
}

#[tauri::command]
fn selftest_requested() -> bool {
    selftest_path().is_some()
}

/// Un son silencieux de 20 secondes, en WAV PCM 8 bits.
fn silent_wav() -> Vec<u8> {
    const RATE: u32 = 8000;
    let data = RATE * 20;
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + data).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(RATE.to_le_bytes());
    wav.extend(RATE.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(8u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(data.to_le_bytes());
    wav.extend(std::iter::repeat_n(128u8, data as usize));
    wav
}

/// Reçoit les formats lus par WebView2, puis vérifie que l’audio survit à la fenêtre.
#[tauri::command]
fn selftest_report(app: AppHandle, formats: serde_json::Value) {
    let Some(out) = selftest_path() else {
        return;
    };
    std::thread::spawn(move || {
        let state = app.state::<Shared>();
        let wav = std::env::temp_dir().join("omnivia-selftest.wav");
        let started = std::fs::write(&wav, silent_wav())
            .map_err(text)
            .and_then(|()| play(&state, &wav));
        std::thread::sleep(Duration::from_secs(2));
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.close();
        }
        std::thread::sleep(Duration::from_secs(3));
        let status = audio(&state);
        let report = serde_json::json!({
            "formats": formats,
            "audio_start_error": started.err(),
            "window_closed": app.get_webview_window("main").is_none(),
            "audio_playing_after_close": status.as_ref().map(|a| a.playing).ok(),
            "audio_position_after_close": status.as_ref().map(|a| a.position).ok(),
        });
        let code = i32::from(std::fs::write(out, report.to_string()).is_err());
        app.exit(code);
    });
}

fn show_window(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("main") {
        window.unminimize()?;
        window.show()?;
        return window.set_focus();
    }
    if let Some(config) = app.config().app.windows.first() {
        WebviewWindowBuilder::from_config(app, config)?.build()?;
    }
    Ok(())
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "show", "Afficher Omnivia", true, None::<&str>)?,
            &MenuItem::with_id(app, "toggle", "Lecture / Pause", true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?,
        ],
    )?;
    let mut tray = TrayIconBuilder::new()
        .tooltip("Omnivia")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                // Créer une fenêtre depuis le fil d’interface peut bloquer WebView2.
                let app = app.clone();
                std::thread::spawn(move || {
                    if let Err(error) = show_window(&app) {
                        eprintln!("Fenêtre impossible à ouvrir : {error}");
                    }
                });
            }
            "toggle" => {
                if let Err(error) = toggle(&app.state::<Shared>()) {
                    eprintln!("Lecture impossible : {error}");
                }
            }
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Shared::default())
        .invoke_handler(tauri::generate_handler![
            choose_file,
            audio_play,
            audio_toggle,
            audio_status,
            recycle_selected,
            print_selected,
            share_selected,
            selftest_requested,
            selftest_report
        ])
        .setup(|app| Ok(build_tray(app.handle())?))
        .build(tauri::generate_context!())?
        .run(|app, event| {
            // Fermeture de la dernière fenêtre : rester actif seulement si de la
            // musique est chargée. `code` est renseigné par « Quitter ».
            if let RunEvent::ExitRequested {
                api, code: None, ..
            } = event
            {
                // En auto-test, rester actif pour écrire le rapport même sans audio.
                if app.state::<Shared>().has_music.load(Ordering::Relaxed)
                    || selftest_path().is_some()
                {
                    api.prevent_exit();
                }
            }
        });
    Ok(())
}
