//! Fichiers que Windows confie à Omnivia (« Ouvrir avec », application par
//! défaut). Hors de la bibliothèque, un fichier est lu sans y être ajouté : il
//! reçoit un identifiant négatif, gardé en mémoire seulement. La page ne peut
//! donc désigner que des chemins réellement reçus (SEC-02).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::UNIX_EPOCH;

use omnivia_core::media::Media;
use omnivia_indexer::meta;
use omnivia_store::{FileRecord, Metadata, Song, Store};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::log;
use crate::organize::{work, Answer};

#[derive(Default)]
struct Inbox {
    /// Chemins reçus, pas encore demandés par la page.
    pending: Vec<PathBuf>,
    /// Fichiers hors bibliothèque : le premier est -1, le suivant -2…
    outside: Vec<(FileRecord, Metadata)>,
}

#[derive(Clone, Default)]
pub struct Opened(Arc<Mutex<Inbox>>);

#[derive(Debug, Serialize)]
pub struct File {
    id: i64,
    name: String,
    media: Media,
    /// Secondes.
    modified: i64,
    width: Option<i64>,
    height: Option<i64>,
    duration_ms: Option<i64>,
    /// Faux pour un fichier hors de la bibliothèque.
    known: bool,
}

fn media_of(path: &Path) -> Option<Media> {
    let extension = path.extension()?.to_string_lossy().to_ascii_lowercase();
    Media::from_extension(&extension)
}

/// Chemins de médias parmi les arguments, relatifs au dossier `cwd` ; le reste
/// est ignoré. L’existence du fichier est vérifiée plus tard, hors du fil d’interface.
fn accepted(args: impl IntoIterator<Item = OsString>, cwd: &Path) -> Vec<PathBuf> {
    args.into_iter()
        .filter_map(|arg| std::path::absolute(cwd.join(arg)).ok())
        .filter(|path| media_of(path).is_some())
        .collect()
}

impl Opened {
    fn inbox(&self) -> MutexGuard<'_, Inbox> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Vrai si au moins un chemin est retenu.
    pub fn receive(&self, args: impl IntoIterator<Item = OsString>, cwd: &Path) -> bool {
        let paths = accepted(args, cwd);
        let fresh = !paths.is_empty();
        self.inbox().pending.extend(paths);
        fresh
    }

    fn take(&self, store: &Store) -> Vec<File> {
        let paths = std::mem::take(&mut self.inbox().pending);
        paths
            .iter()
            .filter_map(|path| known(store, path).or_else(|| self.outside(path)))
            .collect()
    }

    /// Le même chemin garde le même identifiant.
    fn outside(&self, path: &Path) -> Option<File> {
        let media = media_of(path)?;
        let info = std::fs::metadata(path).ok().filter(|info| info.is_file())?;
        let modified_at = info
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .and_then(|time| i64::try_from(time.as_nanos()).ok())
            .unwrap_or(0);
        let metadata = meta::read(path, media);
        let mut inbox = self.inbox();
        let rank = inbox
            .outside
            .iter()
            .position(|(record, _)| record.path == path)
            .unwrap_or(inbox.outside.len());
        let id = -1 - i64::try_from(rank).ok()?;
        let file = File {
            id,
            name: path.file_name()?.to_string_lossy().into_owned(),
            media,
            modified: modified_at / 1_000_000_000,
            width: metadata.width.map(i64::from),
            height: metadata.height.map(i64::from),
            duration_ms: metadata.duration_ms,
            known: false,
        };
        let record = FileRecord {
            id,
            folder: 0,
            path: path.to_path_buf(),
            size: i64::try_from(info.len()).unwrap_or(i64::MAX),
            modified_at,
            media,
            state: "present".into(),
            // Sans empreinte : aucune miniature n’est gardée sur le disque.
            hash: None,
            identity: None,
        };
        if rank == inbox.outside.len() {
            inbox.outside.push((record, metadata));
        } else {
            inbox.outside[rank] = (record, metadata);
        }
        Some(file)
    }

    fn entry(&self, id: i64) -> Option<(FileRecord, Metadata)> {
        let rank = usize::try_from(id.checked_add(1)?.checked_neg()?).ok()?;
        self.inbox().outside.get(rank).cloned()
    }

    /// Fichier de la bibliothèque, ou reçu de Windows si `id` est négatif.
    pub fn file(&self, store: &Store, id: i64) -> Result<FileRecord, &'static str> {
        if id < 0 {
            return self.entry(id).map(|(file, _)| file).ok_or("not_found");
        }
        store.file(id).map_err(|error| error.code())
    }

    /// Piste audio reçue de Windows.
    pub fn song(&self, id: i64) -> Option<Song> {
        let (record, metadata) = self
            .entry(id)
            .filter(|(record, _)| record.media == Media::Audio)?;
        let details: serde_json::Value = metadata
            .details
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default();
        let text = |key: &str| details[key].as_str().map(str::to_owned);
        Some(Song {
            id,
            modified: record.modified_at / 1_000_000_000,
            title: text("title").unwrap_or_else(|| {
                let stem = record.path.file_stem().unwrap_or_default();
                stem.to_string_lossy().into_owned()
            }),
            artist: text("artist").unwrap_or_default(),
            album: text("album").unwrap_or_default(),
            number: 0,
            duration_ms: metadata.duration_ms.unwrap_or(0),
            path: record.path,
        })
    }
}

fn known(store: &Store, path: &Path) -> Option<File> {
    if !path.is_file() {
        return None;
    }
    let detail = store.detail(store.find_file(path).ok()??).ok()?;
    Some(File {
        id: detail.id,
        name: detail.name,
        media: detail.media,
        modified: detail.modified,
        width: detail.width,
        height: detail.height,
        duration_ms: detail.duration_ms,
        known: true,
    })
}

/// Une autre instance a été lancée : ses fichiers sont ouverts dans celle-ci.
pub fn arrive(app: &AppHandle, args: Vec<String>, cwd: &str) {
    // Le premier argument est le programme lui-même.
    let args = args.into_iter().skip(1).map(OsString::from);
    let fresh = app.state::<Opened>().receive(args, Path::new(cwd));
    crate::player::show_window(app);
    if fresh {
        if let Err(error) = app.emit("opened", ()) {
            log::write(&format!("fichier reçu non annoncé : {error}"));
        }
    }
}

/// Fichiers en attente ; la liste est vidée.
#[tauri::command]
pub async fn take_opened(app: AppHandle) -> Answer<Vec<File>> {
    let opened = app.state::<Opened>().inner().clone();
    work(app, move |store, _| Ok(opened.take(store))).await
}

/// Page de Windows où choisir Omnivia par défaut : lui seul peut le décider.
#[tauri::command]
pub async fn open_default_apps() -> Answer<()> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(omnivia_platform::open::default_apps)
            .await
            .map_err(|_| "windows_refused")?
            .map_err(|error| {
                log::write(&format!("applications par défaut : {error}"));
                "windows_refused"
            })
    }
    #[cfg(not(windows))]
    {
        Err("windows_refused")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("omnivia-{}-{name}", std::process::id()));
            fs::create_dir_all(&dir).expect("dossier de test");
            Self(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn arguments_tries_et_relatifs_a_l_autre_instance() {
        let cwd = std::env::temp_dir();
        let full = cwd.join("Été 1.JPG");
        let args = [
            "".into(),
            "--option".into(),
            "notes.txt".into(),
            "film.mkv".into(),
            full.clone().into_os_string(),
        ];
        assert_eq!(accepted(args, &cwd), [cwd.join("film.mkv"), full]);
    }

    #[test]
    fn fichier_hors_bibliotheque_ouvert_sans_y_entrer() {
        let scratch = Scratch::new("ouvert");
        let store = Store::open(&scratch.0.join("omnivia.sqlite")).expect("base");
        fs::write(scratch.0.join("piste.mp3"), "a").expect("piste");
        fs::write(scratch.0.join("photo.png"), "b").expect("photo");
        fs::create_dir(scratch.0.join("dossier.jpg")).expect("dossier");
        let opened = Opened::default();
        let names = ["piste.mp3", "absent.jpg", "dossier.jpg", "photo.png"];
        assert!(opened.receive(names.map(OsString::from), &scratch.0));

        let files = opened.take(&store);
        let seen: Vec<_> = files.iter().map(|f| (f.id, f.name.as_str())).collect();
        assert_eq!(seen, [(-1, "piste.mp3"), (-2, "photo.png")]);
        assert!(files.iter().all(|f| !f.known));
        assert!(opened.take(&store).is_empty(), "liste vidée à la lecture");
        assert_eq!(store.summary().expect("résumé").images, 0);

        // Rouvert, il garde son identifiant.
        opened.receive(["photo.png".into()], &scratch.0);
        assert_eq!(opened.take(&store)[0].id, -2);

        assert_eq!(opened.song(-1).expect("piste").title, "piste");
        assert!(opened.song(-2).is_none(), "une photo ne se joue pas");
        let file = opened.file(&store, -2).expect("photo reçue");
        assert_eq!(file.path, scratch.0.join("photo.png"));
        assert!(!opened.receive(["notes.txt".into()], &scratch.0));
    }

    #[test]
    fn identifiant_negatif_inconnu_refuse() {
        let scratch = Scratch::new("inconnu");
        let store = Store::open(&scratch.0.join("omnivia.sqlite")).expect("base");
        let opened = Opened::default();
        for id in [-1, -2, i64::MIN, 0, 7] {
            assert_eq!(opened.file(&store, id).err(), Some("not_found"), "{id}");
            assert!(opened.song(id).is_none());
        }
        assert!(store.mark_opened(-1).is_err() && store.mark_played(-1).is_err());
    }
}
