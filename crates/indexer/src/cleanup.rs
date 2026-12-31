//! Ménage dans ce qu’Omnivia fabrique lui-même : cache des vignettes, copies de
//! sauvegarde et fichiers de travail. Aucun fichier de l’utilisateur n’est visé.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const GIB: u64 = 1024 * 1024 * 1024;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// Taille maximale du cache des vignettes, recalculables à tout moment.
pub const CACHE_MAX: u64 = GIB;
/// Au-delà de cette taille, les sauvegardes de plus de `BACKUP_KEEP` s’en vont.
pub const BACKUPS_MAX: u64 = GIB;
/// Une sauvegarde plus récente est toujours gardée, quelle que soit la place prise.
pub const BACKUP_KEEP: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// Fichiers ordinaires d’un dossier, sans suivre les liens.
fn files(dir: &Path) -> Vec<(PathBuf, fs::Metadata)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| Some((entry.path(), entry.metadata().ok()?)))
        .filter(|(_, info)| info.is_file())
        .collect()
}

/// Ramène le cache aux quatre cinquièmes de `max` s’il le dépasse, en effaçant
/// d’abord ce qui n’a pas servi depuis le plus longtemps. Renvoie les octets libérés.
pub fn limit_cache(dir: &Path, max: u64) -> u64 {
    let mut files = files(dir);
    let mut total: u64 = files.iter().map(|(_, info)| info.len()).sum();
    if total <= max {
        return 0;
    }
    files.sort_by_key(|(_, info)| info.modified().unwrap_or(UNIX_EPOCH));
    let mut freed = 0;
    for (path, info) in files {
        if total <= max / 5 * 4 {
            break;
        }
        if fs::remove_file(path).is_ok() {
            total -= info.len();
            freed += info.len();
        }
    }
    freed
}

/// Note qu’une vignette a servi, au plus une fois par jour.
pub fn touch(path: &Path) {
    let now = SystemTime::now();
    let stale = fs::metadata(path)
        .and_then(|info| info.modified())
        .is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age > DAY));
    if stale {
        if let Ok(file) = fs::File::options().write(true).open(path) {
            let _ = file.set_modified(now);
        }
    }
}

/// Sauvegardes à retirer, de la plus ancienne à la plus récente. L’âge vient du
/// nom : la copie garde la date de l’original. Un nom inconnu n’est jamais visé.
#[must_use]
pub fn old_backups(dir: &Path, now: SystemTime, keep: Duration, max: u64) -> Vec<PathBuf> {
    let files = files(dir);
    let mut total: u64 = files.iter().map(|(_, info)| info.len()).sum();
    let mut dated: Vec<(SystemTime, PathBuf, u64)> = files
        .into_iter()
        .filter_map(|(path, info)| {
            let name = path.file_name()?.to_string_lossy().into_owned();
            let nanos: u64 = name.split_once('-')?.0.parse().ok()?;
            Some((UNIX_EPOCH + Duration::from_nanos(nanos), path, info.len()))
        })
        .collect();
    dated.sort();
    let mut old = Vec::new();
    for (at, path, size) in dated {
        if total <= max || now.duration_since(at).map_or(true, |age| age <= keep) {
            break;
        }
        total -= size;
        old.push(path);
    }
    old
}

/// Copie de travail laissée par une coupure : elle vient d’un autre lancement et
/// date de plus d’un jour. L’original n’est jamais retiré avant la fin de l’action.
#[must_use]
pub fn abandoned(name: &str, info: &fs::Metadata, now: SystemTime) -> bool {
    let owner = name
        .strip_prefix(".omnivia-tmp-")
        .and_then(|rest| rest.split_once('-'))
        .and_then(|(owner, _)| owner.parse::<u32>().ok());
    // La date de création : celle de modification est recopiée de l’original.
    owner.is_some_and(|owner| owner != std::process::id())
        && info.is_file()
        && info
            .created()
            .is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age > DAY))
}
