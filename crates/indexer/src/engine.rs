//! Synchronisation de l’index avec le disque. Le disque fait foi ; rien n’est
//! oublié tant que l’absence n’est pas constatée dans un dossier lisible.

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime};

use omnivia_core::matcher::Matcher;
use omnivia_core::media::Media;
use omnivia_store::{Found, Pending, Result, Store};

use crate::cleanup;
use crate::fsinfo;
use crate::meta;

/// Un lot d’écritures dure au plus ceci, pour que l’interface voie l’avancement
/// et puisse enregistrer ses réglages.
const BATCH: Duration = Duration::from_millis(250);
const BUFFER: usize = 128 * 1024;

pub enum Scope {
    /// Tous les emplacements : seule analyse qui retire les fichiers disparus.
    All,
    /// Dossiers signalés par la surveillance ; `true` : sous-dossiers compris.
    Dirs(BTreeMap<PathBuf, bool>),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub added: u64,
    pub updated: u64,
    pub restored: u64,
    pub gone: u64,
    pub moved: u64,
    pub cancelled: bool,
    /// Emplacements inaccessibles : rien n’y a été modifié.
    pub unavailable: Vec<i64>,
}

impl Report {
    #[must_use]
    pub fn changed(&self) -> bool {
        self.added + self.updated + self.restored + self.gone + self.moved > 0
    }
}

struct Directory {
    root: i64,
    path: PathBuf,
    relative: PathBuf,
    id: i64,
    deep: bool,
}

struct Run<'a> {
    matcher: &'a Matcher,
    number: i64,
    report: Report,
    vanished: Vec<i64>,
    batch_start: Instant,
}

pub struct Engine {
    store: Store,
}

impl Engine {
    #[must_use]
    pub fn new(store: Store) -> Self {
        Self { store }
    }

    #[must_use]
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// Parcourt les dossiers et met l’index à jour, sans lire les contenus.
    pub fn inventory(&self, scope: &Scope, stop: &AtomicBool, seen: &AtomicU64) -> Result<Report> {
        let matcher = self.store.matcher()?;
        self.store.begin()?;
        let result = self.inventory_in_batch(scope, &matcher, stop, seen);
        match &result {
            Ok(_) => self.store.commit()?,
            Err(_) => self.store.rollback(),
        }
        result
    }

    fn inventory_in_batch(
        &self,
        scope: &Scope,
        matcher: &Matcher,
        stop: &AtomicBool,
        seen: &AtomicU64,
    ) -> Result<Report> {
        self.store.purge_excluded(matcher)?;
        let mut run = Run {
            matcher,
            number: self.store.next_run()?,
            report: Report::default(),
            vanished: Vec::new(),
            batch_start: Instant::now(),
        };
        let roots = self.store.enabled_roots()?;
        let mut queue = Vec::new();
        let mut walked = Vec::new();
        for (root, base) in &roots {
            if matcher.excludes_path(&base.to_string_lossy()) {
                continue;
            }
            if !base.is_dir() {
                run.report.unavailable.push(*root);
                continue;
            }
            match scope {
                Scope::All => {
                    let name = base.to_string_lossy();
                    let id = self
                        .store
                        .upsert_folder(*root, None, Path::new(""), &name)?;
                    walked.push(*root);
                    queue.push(Directory {
                        root: *root,
                        path: base.clone(),
                        relative: PathBuf::new(),
                        id,
                        deep: true,
                    });
                }
                Scope::Dirs(dirs) => {
                    for (dir, deep) in dirs {
                        if let Some(start) = self.known_ancestor(*root, base, dir, *deep)? {
                            queue.push(start);
                        }
                    }
                }
            }
        }
        let mut listed = HashSet::new();
        while let Some(directory) = queue.pop() {
            if stop.load(Ordering::Relaxed) {
                run.report.cancelled = true;
                return Ok(run.report);
            }
            if listed.insert(directory.id) {
                self.list(&directory, &mut run, &mut queue, seen)?;
            }
            if run.batch_start.elapsed() >= BATCH {
                self.store.commit()?;
                self.store.begin()?;
                run.batch_start = Instant::now();
            }
        }
        run.report.moved = self.store.reconcile_moves()?;
        self.store.follow_covers()?;
        for root in walked {
            // L’emplacement a pu disparaître en cours de route (disque retiré).
            if roots.iter().any(|(id, path)| *id == root && path.is_dir()) {
                self.store.purge_missing(root, run.number)?;
            }
        }
        for folder in &run.vanished {
            self.store.drop_folder_if_empty(*folder)?;
        }
        self.store.delete_orphan_contents()?;
        Ok(run.report)
    }

    /// Dossier déjà connu le plus proche de `dir`, à l’intérieur de l’emplacement.
    fn known_ancestor(
        &self,
        root: i64,
        base: &Path,
        dir: &Path,
        deep: bool,
    ) -> Result<Option<Directory>> {
        let Ok(mut relative) = dir.strip_prefix(base).map(Path::to_path_buf) else {
            return Ok(None);
        };
        loop {
            let path = if relative.as_os_str().is_empty() {
                base.to_path_buf()
            } else {
                base.join(&relative)
            };
            if path.is_dir() {
                if let Some(id) = self.store.find_folder(root, &relative)? {
                    return Ok(Some(Directory {
                        root,
                        path,
                        relative,
                        id,
                        deep,
                    }));
                }
            }
            if !relative.pop() {
                return Ok(None);
            }
        }
    }

    /// Compare un dossier du disque avec ce que l’index en sait.
    fn list(
        &self,
        directory: &Directory,
        run: &mut Run<'_>,
        queue: &mut Vec<Directory>,
        seen: &AtomicU64,
    ) -> Result<()> {
        let entries = match fs::read_dir(&directory.path) {
            Ok(entries) => entries,
            // Disparu entre-temps : son parent le constatera.
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            // Accès refusé : ce que l’on savait est conservé.
            Err(_) => return self.store.set_folder_state(directory.id, true),
        };
        self.store.set_folder_state(directory.id, false)?;
        let mut files = self.store.folder_files(directory.id)?;
        let mut folders = self.store.child_folders(directory.id)?;
        let mut complete = true;
        for entry in entries {
            let Ok(entry) = entry else {
                complete = false;
                continue;
            };
            let name = entry.file_name();
            let relative = directory.relative.join(&name);
            // N’ouvre pas le fichier et ne suit ni liens ni jonctions.
            let Ok(info) = entry.metadata() else {
                files.remove(&name);
                folders.remove(&relative);
                continue;
            };
            let label = name.to_string_lossy();
            let path = entry.path();
            // Copies de travail d’Omnivia pendant une écriture.
            if label.starts_with(".omnivia-") {
                if cleanup::abandoned(&label, &info, SystemTime::now()) {
                    let _ = fs::remove_file(&path);
                }
                continue;
            }
            if info.file_type().is_symlink()
                || fsinfo::hidden(&label, &info)
                || run.matcher.excludes_name(&label)
                || run.matcher.excludes_path(&path.to_string_lossy())
            {
                continue;
            }
            if info.is_dir() {
                let (id, deep) = match folders.remove(&relative) {
                    Some(id) => (id, directory.deep),
                    None => {
                        let id = self.store.upsert_folder(
                            directory.root,
                            Some(directory.id),
                            &relative,
                            &label,
                        )?;
                        (id, true)
                    }
                };
                if deep {
                    queue.push(Directory {
                        root: directory.root,
                        path,
                        relative,
                        id,
                        deep,
                    });
                }
                continue;
            }
            let extension = path
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            let Some(media) = Media::from_extension(&extension) else {
                continue;
            };
            if run.matcher.excludes_extension(&extension) {
                continue;
            }
            seen.fetch_add(1, Ordering::Relaxed);
            let size = i64::try_from(info.len()).unwrap_or(i64::MAX);
            let modified_at = fsinfo::nanos(info.modified()).unwrap_or(0);
            let online = fsinfo::online_only(&info);
            let known = files.remove(&name);
            if let Some(known) = &known {
                if known.size == size && known.modified_at == modified_at {
                    let expected = if online { "online" } else { "present" };
                    if known.state != expected {
                        self.store.restore_file(known.id, online)?;
                        // Une nouvelle tentative de lecture n’est pas un changement.
                        if known.state == "missing" {
                            run.report.restored += 1;
                        }
                    }
                    continue;
                }
            }
            let found = Found {
                extension,
                media,
                size,
                modified_at,
                created_at: fsinfo::seconds(info.created()),
                identity: fsinfo::identity(&path, &info),
                online,
                name,
            };
            match known {
                Some(known) => {
                    self.store.update_file(known.id, &found)?;
                    run.report.updated += 1;
                }
                None => {
                    self.store.insert_file(directory.id, &found)?;
                    run.report.added += 1;
                }
            }
        }
        if complete {
            for known in files.values().filter(|k| k.state != "missing") {
                self.store.mark_missing(known.id, run.number)?;
                run.report.gone += 1;
            }
            for folder in folders.into_values() {
                self.store.mark_subtree_missing(folder, run.number)?;
                run.vanished.push(folder);
            }
        }
        Ok(())
    }

    /// Lit un lot de contenus : empreinte et métadonnées. `after` avance à chaque
    /// fichier traité ; zéro fichier renvoyé signifie que la passe est finie.
    pub fn analyze(&self, after: &mut i64, limit: u32, stop: &AtomicBool) -> Result<usize> {
        let pending = self.store.pending_files(*after, limit)?;
        let mut done = 0;
        for file in &pending {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let outcome = read_content(file, stop);
            if stop.load(Ordering::Relaxed) {
                break;
            }
            self.store.begin()?;
            let written = match outcome {
                Outcome::Read(hash, metadata) => self.store.set_content(file, &hash, &metadata),
                Outcome::Failed(code) => self.store.set_file_error(file.id, code),
                // Reste à lire : la prochaine analyse s’en chargera.
                Outcome::Later => Ok(()),
            };
            match written {
                Ok(()) => self.store.commit()?,
                Err(error) => {
                    self.store.rollback();
                    return Err(error);
                }
            }
            *after = file.id;
            done += 1;
        }
        Ok(done)
    }
}

enum Outcome {
    Read([u8; 32], omnivia_store::Metadata),
    Failed(&'static str),
    Later,
}

/// Le fichier est toujours celui de l’inventaire, et son contenu est sur le disque.
fn unchanged(file: &Pending) -> std::io::Result<bool> {
    let info = fs::symlink_metadata(&file.path)?;
    Ok(info.is_file()
        && !fsinfo::online_only(&info)
        && i64::try_from(info.len()).ok() == Some(file.size)
        && fsinfo::nanos(info.modified()).unwrap_or(0) == file.modified_at)
}

pub(crate) fn hash(path: &Path, stop: &AtomicBool) -> std::io::Result<Option<[u8; 32]>> {
    let mut source = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buffer = vec![0; BUFFER];
    loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        match source.read(&mut buffer) {
            Ok(0) => return Ok(Some(*hasher.finalize().as_bytes())),
            Ok(read) => {
                hasher.update(&buffer[..read]);
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
}

fn read_content(file: &Pending, stop: &AtomicBool) -> Outcome {
    let result = (|| {
        if !unchanged(file)? {
            return Ok(Outcome::Later);
        }
        let Some(hash) = hash(&file.path, stop)? else {
            return Ok(Outcome::Later);
        };
        let metadata = meta::read(&file.path, file.media);
        // Modifié pendant la lecture (copie en cours) : l’empreinte serait fausse.
        Ok(if unchanged(file)? {
            Outcome::Read(hash, metadata)
        } else {
            Outcome::Later
        })
    })();
    result.unwrap_or_else(|error: std::io::Error| match error.kind() {
        ErrorKind::NotFound => Outcome::Later,
        ErrorKind::PermissionDenied => Outcome::Failed("denied"),
        _ => Outcome::Failed("unreadable"),
    })
}
