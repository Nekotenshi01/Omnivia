//! Place d’Omnivia dans Windows : ouverture à la connexion, première fenêtre,
//! formats ouverts par défaut, contrat de licence.

use omnivia_core::media::Media;
use omnivia_core::settings::{Language, Settings};
use serde::Serialize;
use tauri::{App, AppHandle, Manager, WebviewWindowBuilder};

use crate::organize::Answer;
use crate::{log, Library};

/// Ligne du Gestionnaire des tâches ; l’installateur retire la même.
#[cfg(windows)]
const NAME: &str = "Omnivia";

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
// Selon le système, une partie seulement sert.
#[allow(dead_code)]
pub enum Startup {
    Off,
    On,
    /// Coupé dans le Gestionnaire des tâches.
    Blocked,
    Unsupported,
}

#[derive(Serialize)]
pub struct Format {
    extension: &'static str,
    /// Omnivia l’ouvre d’un double clic.
    ours: bool,
}

#[derive(Serialize)]
pub struct Family {
    media: Media,
    formats: Vec<Format>,
}

#[derive(Serialize)]
pub struct Integration {
    startup: Startup,
    families: Vec<Family>,
}

/// Réglages enregistrés, ou ceux d’origine si la base ne s’ouvre pas.
pub fn settings(app: &AppHandle) -> Settings {
    app.try_state::<Library>()
        .and_then(|library| {
            let store = library.store.lock().ok()?;
            store.as_ref().ok()?.settings().ok()
        })
        .unwrap_or_default()
}

fn at_sign_in() -> bool {
    #[cfg(windows)]
    {
        std::env::args_os().any(|arg| arg == omnivia_platform::startup::ARGUMENT)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Première fenêtre. À la connexion, « réduit » veut dire : dans la zone de
/// notification si Omnivia y reste, sinon dans la barre des tâches.
pub fn open_window(app: &App) -> tauri::Result<()> {
    let settings = settings(app.handle());
    let quiet = at_sign_in() && settings.start_minimized;
    if quiet && settings.keep_running {
        return Ok(());
    }
    let Some(config) = app.config().app.windows.first() else {
        return Ok(());
    };
    let window = WebviewWindowBuilder::from_config(app.handle(), config)?
        .focused(!quiet)
        .build()?;
    if quiet {
        window.minimize()?;
    }
    Ok(())
}

#[cfg(windows)]
fn is_ours(extension: &str) -> bool {
    let program = omnivia_platform::open::handler(extension);
    std::env::current_exe()
        .ok()
        .zip(program)
        .is_some_and(|(exe, program)| exe.to_string_lossy().eq_ignore_ascii_case(&program))
}

#[cfg(not(windows))]
fn is_ours(_extension: &str) -> bool {
    false
}

fn startup() -> Startup {
    #[cfg(windows)]
    {
        use omnivia_platform::startup::{state, Startup as System};
        match state(NAME) {
            System::Off => Startup::Off,
            System::On => Startup::On,
            System::Blocked => Startup::Blocked,
        }
    }
    #[cfg(not(windows))]
    {
        Startup::Unsupported
    }
}

/// Lu dans Windows à chaque fois : on peut y changer d’avis sans passer par Omnivia.
#[tauri::command]
pub async fn get_integration() -> Answer<Integration> {
    tauri::async_runtime::spawn_blocking(|| Integration {
        startup: startup(),
        families: [Media::Image, Media::Video, Media::Audio]
            .map(|media| Family {
                media,
                formats: media
                    .extensions()
                    .iter()
                    .map(|&extension| Format {
                        extension,
                        ours: is_ours(extension),
                    })
                    .collect(),
            })
            .into(),
    })
    .await
    .map_err(|_| "windows_refused")
}

#[tauri::command]
pub async fn set_startup(on: bool) -> Answer<()> {
    #[cfg(windows)]
    {
        let program = std::env::current_exe().map_err(|_| "windows_refused")?;
        omnivia_platform::startup::set(NAME, on.then_some(program.as_path())).map_err(|error| {
            log::write(&format!("ouverture à la connexion : {error}"));
            "windows_refused"
        })
    }
    #[cfg(not(windows))]
    {
        log::write(&format!("ouverture à la connexion indisponible : {on}"));
        Err("windows_refused")
    }
}

/// Le texte montré par l’installateur.
#[tauri::command]
pub async fn get_license(language: Language) -> Answer<&'static str> {
    Ok(match language {
        Language::Fr => include_str!("../../legal/CLUF.fr.txt"),
        Language::En => include_str!("../../legal/CLUF.en.txt"),
    })
}
