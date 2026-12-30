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

/// Renomme un emplacement, sans écraser ni changer d’extension.
pub fn rename(store: &Store, id: i64, new_name: &str) -> Result<()> {
    let record = store.file(id)?;
    let info = current(&record)?;
    filename::validate(new_name).map_err(|_| Error::BadName)?;
    let extension = |path: &Path| {
        path.extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    };
    if extension(Path::new(new_name)) != extension(&record.path) {
        return Err(Error::Extension);
    }
    if store.matcher()?.excludes_name(new_name) {
        return Err(Error::Excluded);
    }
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
