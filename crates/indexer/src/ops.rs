//! Actions demandées par l’utilisateur sur ses fichiers. Aucune n’est lancée
//! d’office ; chacune revérifie le disque avant d’agir.

use std::ffi::OsStr;
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use omnivia_core::filename;
use omnivia_media::{Fields, Written};
use omnivia_store::{FileRecord, Found, Pending, Store};

use crate::engine;
use crate::fsinfo;
use crate::meta;

/// Envoie un fichier à la Corbeille ; en cas d’échec, il reste en place.
pub type Trash<'a> = &'a dyn Fn(&Path) -> std::result::Result<(), String>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Store(#[from] omnivia_store::Error),
    #[error(transparent)]
    Media(#[from] omnivia_media::Error),
    #[error("lecture ou écriture impossible : {0}")]
    Io(#[from] std::io::Error),
    #[error("le fichier a changé sur le disque : relancez l’analyse")]
    Changed,
    #[error("aucune autre copie vérifiée : ce serait supprimer le dernier exemplaire")]
    LastCopy,
    #[error("un fichier porte déjà ce nom")]
    NameTaken,
    #[error("nom refusé par Windows")]
    BadName,
    #[error("l’extension ne doit pas changer")]
    Extension,
    #[error("ce nom est couvert par une exclusion")]
    Excluded,
    #[error("Corbeille : {0}")]
    Trash(String),
    #[error("le fichier est déjà à la racine de son emplacement")]
    AlreadyRoot,
}

impl Error {
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Store(e) => e.code(),
            Self::Media(e) => e.code(),
            Self::Io(_) => "file_io",
            Self::Changed => "changed",
            Self::LastCopy => "last_copy",
            Self::NameTaken => "name_taken",
            Self::BadName => "bad_name",
            Self::Extension => "extension_change",
            Self::Excluded => "name_excluded",
            Self::Trash(_) => "trash",
            Self::AlreadyRoot => "already_root",
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Le fichier du disque est toujours celui que l’index décrit.
fn current(record: &FileRecord) -> Result<fs::Metadata> {
    let info = fs::symlink_metadata(&record.path).map_err(|_| Error::Changed)?;
    let same = info.is_file()
        && i64::try_from(info.len()).ok() == Some(record.size)
        && fsinfo::nanos(info.modified()).unwrap_or(0) == record.modified_at;
    same.then_some(info).ok_or(Error::Changed)
}

fn hashes_to(path: &Path, hash: &[u8]) -> Result<bool> {
    let found = engine::hash(path, &AtomicBool::new(false))?;
    Ok(found.is_some_and(|f| f.as_slice() == hash))
}

/// Vérifie que le fichier a toujours le contenu enregistré.
fn verified(store: &Store, id: i64) -> Result<(FileRecord, fs::Metadata, Vec<u8>)> {
    let record = store.file(id)?;
    let info = current(&record)?;
    let hash = record
        .hash
        .clone()
        .ok_or(omnivia_store::Error::NotAnalyzed)?;
    if fsinfo::online_only(&info) || !hashes_to(&record.path, &hash)? {
        return Err(Error::Changed);
    }
    Ok((record, info, hash))
}

fn send_to_trash(store: &Store, record: &FileRecord, trash: Trash<'_>) -> Result<()> {
    trash(&record.path).map_err(Error::Trash)?;
    if record.path.exists() {
        return Err(Error::Trash("le fichier est resté en place".into()));
    }
    store.forget_file(record.id)?;
    Ok(())
}

/// Supprime un emplacement, seulement si une autre copie identique, qui est un
/// autre fichier physique, existe bien sur le disque.
pub fn trash_location(store: &Store, id: i64, trash: Trash<'_>) -> Result<()> {
    let (record, info, hash) = verified(store, id)?;
    let target = fsinfo::identity(&record.path, &info);
    let survivor = store.detail(id)?.locations.into_iter().any(|other| {
        other.id != id
            && verified(store, other.id).is_ok_and(|(copy, info, other_hash)| {
                other_hash == hash
                    && target.is_some()
                    && fsinfo::identity(&copy.path, &info) != target
            })
    });
    if !survivor {
        return Err(Error::LastCopy);
    }
    send_to_trash(store, &record, trash)
}

/// Supprime ce fichier à la demande, même s’il est le seul exemplaire : il va à
/// la Corbeille.
pub fn trash_file(store: &Store, id: i64, trash: Trash<'_>) -> Result<()> {
    let record = store.file(id)?;
    current(&record)?;
    send_to_trash(store, &record, trash)
}

/// Fait entrer dans un album un fichier choisi ailleurs, en le déplaçant.
pub fn import(store: &Store, folder: i64, from: &Path, trash: Trash<'_>) -> Result<()> {
    let info = fs::symlink_metadata(from).map_err(|_| Error::Changed)?;
    let name = from.file_name().ok_or(Error::BadName)?;
    let extension = from.extension().map(|e| e.to_string_lossy().to_lowercase());
    if !info.is_file()
        || fsinfo::online_only(&info)
        || extension
            .and_then(|e| omnivia_core::media::Media::from_extension(&e))
            .is_none()
    {
        return Err(omnivia_media::Error::Unsupported.into());
    }
    let shown = name.to_string_lossy();
    filename::validate(&shown).map_err(|_| Error::BadName)?;
    if store.matcher()?.excludes_name(&shown) {
        return Err(Error::Excluded);
    }
    let directory = store.folder_path(folder)?;
    if !fs::symlink_metadata(&directory).is_ok_and(|info| info.is_dir()) {
        return Err(Error::Changed);
    }
    let target = directory.join(name);
    if !relocate(from, &target)? {
        let hash = engine::hash(from, &AtomicBool::new(false))?.ok_or(Error::Changed)?;
        copy_then_trash(from, &target, hash.as_slice(), trash)?;
    }
    Ok(())
}

/// Suppression complète : tous les emplacements du contenu. `expected` est le
/// nombre montré à l’utilisateur ; s’il a changé, rien n’est fait.
pub fn trash_everywhere(
    store: &Store,
    id: i64,
    expected: usize,
    trash: Trash<'_>,
) -> Result<usize> {
    let locations = store.detail(id)?.locations;
    if locations.len() != expected {
        return Err(Error::Changed);
    }
    // Tout est vérifié avant le premier envoi.
    let records = locations
        .iter()
        .map(|l| verified(store, l.id).map(|v| v.0))
        .collect::<Result<Vec<_>>>()?;
    let mut done = 0;
    for record in &records {
        // Deux chemins vers un même fichier : le premier envoi a suffi.
        if record.path.exists() {
            send_to_trash(store, record, trash)?;
        } else {
            store.forget_file(record.id)?;
        }
        done += 1;
    }
    Ok(done)
}

/// Nom accepté par Windows, même extension, non exclu.
fn check_name(store: &Store, record: &FileRecord, name: &str) -> Result<()> {
    filename::validate(name).map_err(|_| Error::BadName)?;
    let extension = |path: &Path| {
        path.extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    };
    if extension(Path::new(name)) != extension(&record.path) {
        return Err(Error::Extension);
    }
    if store.matcher()?.excludes_name(name) {
        return Err(Error::Excluded);
    }
    Ok(())
}

/// Renomme un emplacement, sans écraser ni changer d’extension.
pub fn rename(store: &Store, id: i64, new_name: &str) -> Result<()> {
    let record = store.file(id)?;
    let info = current(&record)?;
    check_name(store, &record, new_name)?;
    let target = record.path.with_file_name(new_name);
    if target == record.path {
        return Ok(());
    }
    // Un changement de casse seul désigne le même fichier sous Windows.
    let same_file = fs::symlink_metadata(&target).is_ok_and(|other| {
        fsinfo::identity(&target, &other) == fsinfo::identity(&record.path, &info)
    });
    if !same_file && fs::symlink_metadata(&target).is_ok() {
        return Err(Error::NameTaken);
    }
    #[cfg(windows)]
    omnivia_platform::fsops::rename_new(&record.path, &target).map_err(|_| Error::NameTaken)?;
    #[cfg(not(windows))]
    fs::rename(&record.path, &target)?;
    store.renamed(id, OsStr::new(new_name))?;
    Ok(())
}

/// Renomme sans écraser ; `false` si la destination est sur un autre disque.
fn relocate(from: &Path, to: &Path) -> Result<bool> {
    if fs::symlink_metadata(to).is_ok() {
        return Err(Error::NameTaken);
    }
    #[cfg(windows)]
    {
        match omnivia_platform::fsops::rename_new(from, to) {
            Ok(()) => Ok(true),
            Err(omnivia_platform::Error::Windows(e)) if omnivia_platform::fsops::other_disk(&e) => {
                Ok(false)
            }
            Err(e) => Err(std::io::Error::other(e.to_string()).into()),
        }
    }
    #[cfg(not(windows))]
    {
        match fs::rename(from, to) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => Ok(false),
            Err(e) => Err(e.into()),
        }
    }
}

/// Déplacement vers un autre disque : copie, vérification, puis la source va à
/// la Corbeille. À chaque interruption possible, la source reste lisible.
pub fn copy_then_trash(from: &Path, to: &Path, hash: &[u8], trash: Trash<'_>) -> Result<()> {
    let temporary = to.with_file_name(format!(
        ".omnivia-tmp-{}-{}",
        std::process::id(),
        to.file_name().unwrap_or_default().to_string_lossy()
    ));
    let copied = (|| -> Result<()> {
        let modified = fs::metadata(from)?.modified()?;
        fs::copy(from, &temporary)?;
        let file = fs::File::options().write(true).open(&temporary)?;
        file.set_modified(modified)?;
        file.sync_all()?;
        if !hashes_to(&temporary, hash)? {
            return Err(Error::Changed);
        }
        if !relocate(&temporary, to)? {
            return Err(std::io::Error::other("destination incohérente").into());
        }
        Ok(())
    })();
    if copied.is_err() {
        let _ = fs::remove_file(&temporary);
        return copied;
    }
    if let Err(reason) = trash(from) {
        // La source n’a pas pu partir : la copie est retirée, rien n’a changé.
        if from.exists() {
            fs::remove_file(to)?;
        }
        return Err(Error::Trash(reason));
    }
    Ok(())
}

/// Déplace un fichier dans un autre album, avec éventuellement un nouveau nom
/// pour résoudre un conflit. Rien n’est jamais écrasé.
pub fn move_to(
    store: &Store,
    id: i64,
    folder: i64,
    new_name: Option<&str>,
    trash: Trash<'_>,
) -> Result<()> {
    let record = store.file(id)?;
    current(&record)?;
    let directory = store.folder_path(folder)?;
    if !fs::symlink_metadata(&directory).is_ok_and(|info| info.is_dir()) {
        return Err(Error::Changed);
    }
    let name = match new_name {
        Some(name) => {
            check_name(store, &record, name)?;
            OsStr::new(name).to_os_string()
        }
        None => record.path.file_name().unwrap_or_default().to_os_string(),
    };
    let target = directory.join(&name);
    if folder == record.folder && target == record.path {
        return Ok(());
    }
    if !relocate(&record.path, &target)? {
        let (record, _, hash) = verified(store, id)?;
        copy_then_trash(&record.path, &target, &hash, trash)?;
    }
    store.moved(id, folder, &name)?;
    Ok(())
}

/// « Retirer de l’album » : le fichier remonte à la racine de son emplacement.
pub fn move_to_root(
    store: &Store,
    id: i64,
    new_name: Option<&str>,
    trash: Trash<'_>,
) -> Result<()> {
    let folder = store.file(id)?.folder;
    let root = store.root_folder(folder)?;
    if root == folder {
        return Err(Error::AlreadyRoot);
    }
    move_to(store, id, root, new_name, trash)
}

/// Relit un fichier qu’Omnivia vient de modifier.
fn refresh(store: &Store, record: &FileRecord) -> Result<()> {
    let info = fs::symlink_metadata(&record.path)?;
    let size = i64::try_from(info.len()).unwrap_or(i64::MAX);
    let modified_at = fsinfo::nanos(info.modified()).unwrap_or(0);
    store.update_file(
        record.id,
        &Found {
            name: record.path.file_name().unwrap_or_default().to_os_string(),
            extension: String::new(),
            media: record.media,
            size,
            modified_at,
            created_at: fsinfo::seconds(info.created()),
            identity: fsinfo::identity(&record.path, &info),
            online: false,
        },
    )?;
    if let Some(hash) = engine::hash(&record.path, &AtomicBool::new(false))? {
        let pending = Pending {
            id: record.id,
            path: record.path.clone(),
            media: record.media,
            size,
            modified_at,
        };
        store.set_content(&pending, &hash, &meta::read(&record.path, record.media))?;
    }
    store.delete_orphan_contents()?;
    Ok(())
}

/// Écrit dans un fichier les champs demandés, en gardant l’original de côté.
pub fn write_metadata(store: &Store, id: i64, changes: &Fields, backups: &Path) -> Result<Written> {
    let record = store.file(id)?;
    current(&record)?;
    let written = omnivia_media::write(&record.path, changes, backups)?;
    refresh(store, &record)?;
    Ok(written)
}
