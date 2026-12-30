//! Miniatures servies à l’interface par une adresse interne
//! `thumb://<fichier>-<taille>-<version>`, et gardées en cache par contenu.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

use omnivia_store::Store;
use tauri::http::{Response, StatusCode};
use tauri::UriSchemeResponder;

const SIZES: [u32; 2] = [256, 1024];
const WORKERS: usize = 3;

pub struct Thumbnails(Sender<(String, UriSchemeResponder)>);

impl Thumbnails {
    /// Quelques fils suffisent : une grille demande des dizaines d’images à la fois.
    pub fn start(database: Option<PathBuf>) -> Self {
        let (sender, receiver) = channel();
        let receiver = Arc::new(Mutex::new(receiver));
        for _ in 0..WORKERS {
            let (receiver, database) = (Arc::clone(&receiver), database.clone());
            std::thread::spawn(move || worker(&receiver, database.as_deref()));
        }
        Self(sender)
    }

    pub fn request(&self, path: &str, responder: UriSchemeResponder) {
        // Si les fils sont arrêtés, la demande reste sans réponse : l’application se ferme.
        let _ = self.0.send((path.to_owned(), responder));
    }
}

fn worker(receiver: &Mutex<Receiver<(String, UriSchemeResponder)>>, database: Option<&Path>) {
    let store = database.and_then(|file| Store::connect(file).ok());
    loop {
        let next = receiver.lock().ok().and_then(|queue| queue.recv().ok());
        let Some((path, responder)) = next else {
            return;
        };
        let image = store
            .as_ref()
            .zip(database.and_then(Path::parent))
            .and_then(|(store, data)| image(store, data, &path));
        let response = match image {
            Some(bytes) => Response::builder()
                .header("Content-Type", "image/jpeg")
                .header("Cache-Control", "max-age=31536000")
                .body(bytes),
            None => Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Vec::new()),
        };
        if let Ok(response) = response {
            responder.respond(response);
        }
    }
}

fn image(store: &Store, data: &Path, request: &str) -> Option<Vec<u8>> {
    let mut parts = request.trim_matches('/').split('-');
    let id: i64 = parts.next()?.parse().ok()?;
    let size: u32 = parts.next()?.parse().ok()?;
    if !SIZES.contains(&size) {
        return None;
    }
    let record = store.file(id).ok()?;
    if record.state == "online" {
        return None;
    }
    let cached = record.hash.as_ref().map(|hash| {
        let name: String = hash.iter().map(|b| format!("{b:02x}")).collect();
        data.join("miniatures").join(format!("{name}-{size}.jpg"))
    });
    if let Some(bytes) = cached.as_ref().and_then(|file| fs::read(file).ok()) {
        return Some(bytes);
    }
    let bytes = omnivia_media::thumbnail(&record.path, size).ok()?;
    // Un cache impossible à écrire n’empêche pas l’affichage.
    if let Some(file) = cached {
        if let Some(dir) = file.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::write(file, &bytes);
    }
    Some(bytes)
}
