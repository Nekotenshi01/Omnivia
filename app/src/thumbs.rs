//! Images et vidéos servies à l’interface par deux adresses internes, qui ne
//! désignent les fichiers que par leur identifiant :
//! `thumb://<fichier>-<taille>-<version>` (miniatures, gardées en cache par
//! contenu ; `p<playlist>` pour la pochette d’une playlist) et `media://<fichier>-<version>` (affichage et lecture).
//! Un identifiant négatif désigne un fichier reçu de Windows (voir `opened`).

use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

use omnivia_core::media::Media;
use omnivia_indexer::cleanup;
use omnivia_store::{FileRecord, Store};
use tauri::http::{HeaderValue, Request, Response, StatusCode};
use tauri::UriSchemeResponder;

use crate::opened::Opened;
use crate::organize::{work, Answer};

/// Pochettes, grilles, fiche.
const SIZES: [u32; 3] = [256, 512, 1024];
/// Image reçue de la page, au plus.
const MAX_FRAME: usize = 4 * 1024 * 1024;
/// Un original plus gros n’est pas utilisé tel quel en vignette.
const MAX_ORIGINAL: u64 = 5 * 1024 * 1024;

type Job = (Request<Vec<u8>>, UriSchemeResponder);

#[derive(Clone, Copy)]
enum Kind {
    Thumbnail,
    Media,
}

pub struct Server(Sender<Job>);

impl Server {
    fn start(database: Option<PathBuf>, opened: &Opened, kind: Kind, workers: usize) -> Self {
        let (sender, receiver) = channel();
        let receiver = Arc::new(Mutex::new(receiver));
        for _ in 0..workers {
            let (receiver, database) = (Arc::clone(&receiver), database.clone());
            let opened = opened.clone();
            std::thread::spawn(move || worker(&receiver, database.as_deref(), &opened, kind));
        }
        Self(sender)
    }

    fn request(&self, request: Request<Vec<u8>>, responder: UriSchemeResponder) {
        // Si les fils sont arrêtés, l’application se ferme.
        let _ = self.0.send((request, responder));
    }
}

/// Deux files séparées : une grille en cours de calcul ne retarde pas une vidéo.
pub struct Servers {
    thumbnails: Server,
    media: Server,
}

impl Servers {
    pub fn start(database: Option<PathBuf>, opened: Opened) -> Self {
        if let Some(database) = database.clone() {
            std::thread::spawn(move || {
                purge(&database);
                tidy(&database);
            });
        }
        Self {
            thumbnails: Server::start(
                database.clone(),
                &opened,
                Kind::Thumbnail,
                thumbnail_workers(),
            ),
            media: Server::start(database, &opened, Kind::Media, 2),
        }
    }

    pub fn thumbnail(&self, request: Request<Vec<u8>>, responder: UriSchemeResponder) {
        self.thumbnails.request(request, responder);
    }

    pub fn media(&self, request: Request<Vec<u8>>, responder: UriSchemeResponder) {
        self.media.request(request, responder);
    }
}

/// Un fil par cœur, un laissé à l’interface ; borné, car chaque grande photo
/// décodée occupe des dizaines de Mo.
fn thumbnail_workers() -> usize {
    std::thread::available_parallelism()
        .map_or(3, |n| n.get().saturating_sub(1))
        .clamp(3, 6)
}

/// Efface les miniatures des contenus disparus ou modifiés (ce n’est qu’un cache).
fn purge(database: &Path) {
    let Some(known) = Store::connect(database)
        .and_then(|store| store.known_hashes())
        .ok()
    else {
        return;
    };
    let known: std::collections::HashSet<String> = known.iter().map(|h| hex(h)).collect();
    let Some(entries) = database
        .parent()
        .and_then(|data| fs::read_dir(data.join("miniatures")).ok())
    else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name
            .split_once('-')
            .is_some_and(|(hash, _)| !known.contains(hash))
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Borne le cache des vignettes et les sauvegardes. Ces dernières vont à la
/// Corbeille : ce sont des originaux.
fn tidy(database: &Path) {
    let Some(data) = database.parent() else {
        return;
    };
    let freed = cleanup::limit_cache(&data.join("miniatures"), cleanup::CACHE_MAX);
    let old = cleanup::old_backups(
        &data.join("sauvegardes"),
        std::time::SystemTime::now(),
        cleanup::BACKUP_KEEP,
        cleanup::BACKUPS_MAX,
    );
    let sent = old
        .iter()
        .take_while(|path| crate::organize::trash(path).is_ok())
        .count();
    if freed > 0 || !old.is_empty() {
        crate::log::write(&format!(
            "ménage : {freed} octets de vignettes, {sent} sauvegardes sur {} à la Corbeille",
            old.len()
        ));
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn worker(receiver: &Mutex<Receiver<Job>>, database: Option<&Path>, opened: &Opened, kind: Kind) {
    let store = database.and_then(|file| Store::connect(file).ok());
    loop {
        let next = receiver.lock().ok().and_then(|queue| queue.recv().ok());
        let Some((request, responder)) = next else {
            return;
        };
        let response = catch_unwind(AssertUnwindSafe(|| {
            store
                .as_ref()
                .zip(database.and_then(Path::parent))
                .and_then(|(store, data)| match kind {
                    Kind::Thumbnail => thumbnail(store, opened, data, &request),
                    Kind::Media => media(store, opened, data, &request),
                })
        }))
        .ok()
        .flatten();
        let mut response = response.unwrap_or_else(|| {
            let mut missing = Response::new(Vec::new());
            *missing.status_mut() = StatusCode::NOT_FOUND;
            missing
        });
        // Un identifiant négatif désignera un autre fichier au prochain démarrage.
        if request.uri().path().starts_with("/-") {
            if let Some(cache) = response.headers_mut().get_mut("Cache-Control") {
                *cache = HeaderValue::from_static("no-store");
            }
        }
        responder.respond(response);
    }
}

fn answer(mime: &str, bytes: Vec<u8>) -> Option<Response<Vec<u8>>> {
    Response::builder()
        .header("Content-Type", mime)
        .header("Cache-Control", "max-age=31536000")
        // Une image vectorielle ouverte directement ne doit rien exécuter.
        .header(
            "Content-Security-Policy",
            "default-src 'none'; style-src 'unsafe-inline'",
        )
        .body(bytes)
        .ok()
}

/// Identifiant en tête de l’adresse, avec son signe éventuel, et ce qui le suit.
fn address(path: &str) -> Option<(&str, &str)> {
    let path = path.trim_matches('/');
    let end = path.get(1..)?.find('-').map_or(path.len(), |at| at + 1);
    Some((&path[..end], path[end..].trim_start_matches('-')))
}

/// Un fichier « en ligne » n’est pas ouvert.
fn record(store: &Store, opened: &Opened, id: &str) -> Option<FileRecord> {
    let record = opened.file(store, id.parse().ok()?).ok()?;
    (record.state != "online").then_some(record)
}

/// Image calculée une fois puis relue ; le nom porte l’empreinte du contenu,
/// donc un fichier modifié est recalculé.
fn cached(
    data: &Path,
    record: &FileRecord,
    suffix: &str,
    make: impl FnOnce() -> Option<Vec<u8>>,
) -> Option<Vec<u8>> {
    let file = record.hash.as_ref().map(|hash| {
        data.join("miniatures")
            .join(format!("{}-{suffix}.jpg", hex(hash)))
    });
    if let Some(bytes) = file.as_ref().and_then(|file| fs::read(file).ok()) {
        file.iter().for_each(|file| cleanup::touch(file));
        return Some(bytes);
    }
    let bytes = make()?;
    // Un cache impossible à écrire n’empêche pas l’affichage.
    if let Some(file) = file {
        if let Some(dir) = file.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::write(file, &bytes);
    }
    Some(bytes)
}

fn thumbnail(
    store: &Store,
    opened: &Opened,
    data: &Path,
    request: &Request<Vec<u8>>,
) -> Option<Response<Vec<u8>>> {
    let (name, rest) = address(request.uri().path())?;
    let size: u32 = rest.split('-').next()?.parse().ok()?;
    if !SIZES.contains(&size) {
        return None;
    }
    // « p12-… » : la pochette choisie pour la playlist 12.
    if let Some(playlist) = name.strip_prefix('p') {
        let image = store.playlist_cover(playlist.parse().ok()?).ok()??;
        return answer("image/jpeg", omnivia_media::shrink(&image, size).ok()?);
    }
    let mut record = record(store, opened, name)?;
    let chosen = record
        .hash
        .as_ref()
        .and_then(|hash| store.artwork(hash).ok().flatten());
    if let Some(image) = chosen {
        return answer("image/jpeg", omnivia_media::shrink(&image, size).ok()?);
    }
    if record.media == Media::Audio {
        let own = cached(data, &record, &format!("pochette{size}"), || {
            omnivia_media::cover(&record.path, size).ok()
        });
        if let Some(bytes) = own {
            return answer("image/jpeg", bytes);
        }
        record = store.file(store.folder_image(record.folder).ok()??).ok()?;
    }
    let made = cached(data, &record, &size.to_string(), || {
        omnivia_media::thumbnail(&record.path, size).ok()
    });
    if let Some(bytes) = made {
        return answer("image/jpeg", bytes);
    }
    // Vidéo que Windows ne sait pas illustrer : image tirée par la page.
    if record.media == Media::Video {
        let frame = fs::read(frame_file(data, record.hash.as_ref()?)).ok()?;
        return answer("image/jpeg", omnivia_media::shrink(&frame, size).ok()?);
    }
    // SVG et AVIF : la WebView sait les réduire elle-même.
    let mime = omnivia_media::serve::mime(&record.path)
        .filter(|mime| matches!(*mime, "image/svg+xml" | "image/avif"))?;
    let small = fs::metadata(&record.path).ok()?.len() <= MAX_ORIGINAL;
    answer(mime, small.then(|| fs::read(&record.path).ok())??)
}

fn frame_file(data: &Path, hash: &[u8]) -> PathBuf {
    data.join("miniatures")
        .join(format!("{}-auto.jpg", hex(hash)))
}

/// Garde l’image tirée par la page d’une vidéo sans miniature. Elle est décodée
/// puis réécrite : seul un vrai JPEG entre dans le cache.
#[tauri::command]
pub async fn save_frame(app: tauri::AppHandle, id: i64, image: Vec<u8>) -> Answer<()> {
    work(app, move |store, data| {
        let record = store.file(id)?;
        let hash = record
            .hash
            .filter(|_| record.media == Media::Video && image.len() <= MAX_FRAME)
            .ok_or(omnivia_media::Error::Unsupported)?;
        let image = omnivia_media::shrink(&image, SIZES[2])
            .map_err(|_| omnivia_media::Error::Unsupported)?;
        let file = frame_file(data, &hash);
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir)?;
        }
        Ok(fs::write(file, image)?)
    })
    .await
}

fn media(
    store: &Store,
    opened: &Opened,
    data: &Path,
    request: &Request<Vec<u8>>,
) -> Option<Response<Vec<u8>>> {
    let record = record(store, opened, address(request.uri().path())?.0)?;
    let Some(mime) = omnivia_media::serve::mime(&record.path) else {
        // TIFF, HEIC, RAW : version convertie.
        let bytes = cached(data, &record, "full", || {
            omnivia_media::rendition(&record.path).ok()
        })?;
        return answer("image/jpeg", bytes);
    };
    let range = request
        .headers()
        .get("range")
        .and_then(|value| value.to_str().ok());
    let builder = Response::builder()
        .header("Content-Type", mime)
        .header("Accept-Ranges", "bytes")
        // Sans quoi la page ne peut pas tirer une image d’une vidéo. L’adresse
        // n’existe que dans la fenêtre d’Omnivia.
        .header("Access-Control-Allow-Origin", "*")
        .header(
            "Content-Security-Policy",
            "default-src 'none'; style-src 'unsafe-inline'",
        );
    match omnivia_media::serve::part(&record.path, range).ok()? {
        Some(part) => match part.range {
            Some((start, end, size)) => builder
                .status(StatusCode::PARTIAL_CONTENT)
                .header("Content-Range", format!("bytes {start}-{end}/{size}"))
                .body(part.bytes),
            None => builder.body(part.bytes),
        },
        None => builder
            .status(StatusCode::RANGE_NOT_SATISFIABLE)
            .body(Vec::new()),
    }
    .ok()
}

#[cfg(test)]
mod tests {
    use super::address;

    #[test]
    fn adresses_avec_ou_sans_signe() {
        assert_eq!(address("/12-512-99"), Some(("12", "512-99")));
        assert_eq!(address("/-3-512-99"), Some(("-3", "512-99")));
        assert_eq!(address("/p4-256-1"), Some(("p4", "256-1")));
        assert_eq!(address("/7"), Some(("7", "")));
        assert_eq!(address("/"), None);
    }
}
