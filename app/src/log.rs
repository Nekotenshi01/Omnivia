//! Journal local minimal, limité en taille. Aucun chemin ni contenu personnel.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_BYTES: u64 = 512 * 1024;
static FILE: OnceLock<PathBuf> = OnceLock::new();

pub fn init(dir: &Path) {
    let file = dir.join("omnivia.log");
    if fs::metadata(&file).is_ok_and(|m| m.len() > MAX_BYTES) {
        // Une seule archive : l’ancienne est remplacée.
        let _ = fs::rename(&file, dir.join("omnivia.old.log"));
    }
    let _ = FILE.set(file);
    let report = std::panic::take_hook();
    // Seul l’endroit du code est noté : le message pourrait contenir un chemin.
    std::panic::set_hook(Box::new(move |info| {
        if let Some(at) = info.location() {
            write(&format!("panne interne : {}:{}", at.file(), at.line()));
        }
        report(info);
    }));
}

/// Un journal impossible à écrire ne doit pas arrêter l’application.
pub fn write(message: &str) {
    let Some(file) = FILE.get() else { return };
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    if let Ok(mut out) = OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(out, "{time} {message}");
    }
}
