//! Application d’essai de l’étape 02 : un bouton par risque à valider.

// Pas de console à côté de la fenêtre (WIN-14).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod app;

#[cfg(windows)]
fn main() {
    if let Err(error) = app::run() {
        eprintln!("Omnivia n’a pas pu démarrer : {error}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Omnivia ne fonctionne que sous Windows.");
    std::process::exit(1);
}
