//! Requêtes de l’index : inventaire, contenus, synchronisation et consultation.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use omnivia_core::matcher::Matcher;
use omnivia_core::media::Media;
use rusqlite::{params, OptionalExtension};
use serde::Serialize;

use crate::library::Folders;
use crate::{paths, Result, Store};

/// Un fichier présent sur le disque, tel que l’inventaire le décrit.
#[derive(Debug, Clone)]
pub struct Found {
    pub name: OsString,
    pub extension: String,
    pub media: Media,
    pub size: i64,
    /// Nanosecondes depuis 1970.
    pub modified_at: i64,
    pub created_at: Option<i64>,
    /// Identifiant du fichier sur son volume, s’il a pu être lu.
    pub identity: Option<Vec<u8>>,
    /// Fichier « en ligne uniquement » : présent mais jamais lu.
    pub online: bool,
}

#[derive(Debug, Clone)]
pub struct Known {
    pub id: i64,
    pub size: i64,
    pub modified_at: i64,
    pub state: String,
}

/// Ce que la lecture d’un fichier a permis d’apprendre.
#[derive(Debug, Clone, Default)]
pub struct Metadata {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_ms: Option<i64>,
    pub orientation: Option<u16>,
    pub embedded_date: Option<String>,
    /// Objet JSON : appareil, titre, artiste, etc.
    pub details: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Pending {
    pub id: i64,
    pub path: PathBuf,
    pub media: Media,
    pub size: i64,
    pub modified_at: i64,
}

#[derive(Debug, Default, Serialize, PartialEq, Eq)]
pub struct Summary {
    pub images: i64,
    pub videos: i64,
    pub audios: i64,
    pub bytes: i64,
    /// Fichiers dont le contenu reste à lire.
    pub pending: i64,
    /// Contenus présents à au moins deux emplacements.
    pub duplicates: i64,
    pub missing: i64,
    pub online: i64,
    pub errors: i64,
    pub denied_folders: i64,
}

#[derive(Debug, Serialize)]
pub struct AlbumFolder {
    pub id: i64,
    pub name: String,
    /// Fichiers visibles, sous-dossiers compris.
    pub count: i64,
    /// Image de couverture : identifiant et date (pour la miniature).
    pub cover: Option<(i64, i64)>,
}

#[derive(Debug, Serialize)]
pub struct AlbumFile {
    pub id: i64,
    pub name: String,
    pub media: Media,
    pub size: i64,
    /// Secondes depuis 1970.
    pub modified: i64,
    pub date_taken: Option<String>,
    pub state: String,
}

#[derive(Debug, Serialize)]
pub struct Album {
    /// Du haut vers le dossier courant ; vide à la racine de la bibliothèque.
    pub trail: Vec<(i64, String)>,
    pub folders: Vec<AlbumFolder>,
    pub files: Vec<AlbumFile>,
    pub total_files: i64,
    /// Couverture choisie à la main pour le dossier affiché.
    pub custom_cover: bool,
}

#[derive(Debug, Serialize)]
pub struct Problem {
    pub path: String,
    /// `online`, `denied`, `unreadable` ou `changing`.
    pub code: String,
}

pub(crate) const VISIBLE: &str = "f.state <> 'missing' AND r.enabled = 1";
pub(crate) const FILES_WITH_ROOT: &str = "files f JOIN folders d ON d.id = f.folder_id \
                               JOIN roots r ON r.id = d.root_id";

fn key_bytes(name: &std::ffi::OsStr) -> Vec<u8> {
    paths::encode(Path::new(name))
}

/// Ajoute à chaque dossier les fichiers de ses sous-dossiers.
fn add_to_parents(folders: &mut Folders) {
    let direct: Vec<(Option<i64>, i64)> = folders
        .values()
        .filter(|(_, _, count)| *count > 0)
        .map(|(parent, _, count)| (*parent, *count))
        .collect();
    for (mut parent, count) in direct {
        while let Some((next, _, total)) = parent.and_then(|id| folders.get_mut(&id)) {
            *total += count;
            parent = *next;
        }
    }
}

impl Store {
    /// Début et fin d’un lot d’écritures.
    pub fn begin(&self) -> Result<()> {
        self.0.execute_batch("BEGIN IMMEDIATE")?;
        Ok(())
    }

    pub fn commit(&self) -> Result<()> {
        self.0.execute_batch("COMMIT")?;
        Ok(())
    }

    pub fn rollback(&self) {
        if !self.0.is_autocommit() {
            let _ = self.0.execute_batch("ROLLBACK");
        }
    }

    pub fn next_run(&self) -> Result<i64> {
        Ok(self.0.query_row(
            "INSERT INTO settings (key, value) VALUES ('run', '1')
             ON CONFLICT (key) DO UPDATE SET value = CAST(value AS INTEGER) + 1
             RETURNING CAST(value AS INTEGER)",
            [],
            |row| row.get(0),
        )?)
    }

    /// Emplacements activés, avec leur chemin.
    pub fn enabled_roots(&self) -> Result<Vec<(i64, PathBuf)>> {
        let mut statement = self
            .0
            .prepare("SELECT id, path FROM roots WHERE enabled = 1 ORDER BY id")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get(0)?, paths::decode(&row.get::<_, Vec<u8>>(1)?)))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn upsert_folder(
        &self,
        root: i64,
        parent: Option<i64>,
        relative: &Path,
        name: &str,
    ) -> Result<i64> {
        let mut statement = self.0.prepare_cached(
            "INSERT INTO folders (root_id, parent_id, name, rel_path) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (root_id, rel_path) DO UPDATE SET parent_id = excluded.parent_id
             RETURNING id",
        )?;
        Ok(statement.query_row(
            params![root, parent, name, paths::encode(relative)],
            |row| row.get(0),
        )?)
    }

    pub fn find_folder(&self, root: i64, relative: &Path) -> Result<Option<i64>> {
        Ok(self
            .0
            .query_row(
                "SELECT id FROM folders WHERE root_id = ?1 AND rel_path = ?2",
                params![root, paths::encode(relative)],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn set_folder_state(&self, folder: i64, denied: bool) -> Result<()> {
        self.0
            .prepare_cached("UPDATE folders SET state = ?2 WHERE id = ?1")?
            .execute(params![folder, if denied { "denied" } else { "present" }])?;
        Ok(())
    }

    /// Sous-dossiers connus, indexés par leur chemin relatif.
    pub fn child_folders(&self, folder: i64) -> Result<HashMap<PathBuf, i64>> {
        let mut statement = self
            .0
            .prepare_cached("SELECT rel_path, id FROM folders WHERE parent_id = ?1")?;
        let rows = statement.query_map([folder], |row| {
            Ok((paths::decode(&row.get::<_, Vec<u8>>(0)?), row.get(1)?))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Fichiers connus d’un dossier, indexés par leur nom.
    pub fn folder_files(&self, folder: i64) -> Result<HashMap<OsString, Known>> {
        let mut statement = self.0.prepare_cached(
            "SELECT name, id, size, modified_at, state FROM files WHERE folder_id = ?1",
        )?;
        let rows = statement.query_map([folder], |row| {
            Ok((
                paths::decode(&row.get::<_, Vec<u8>>(0)?).into_os_string(),
                Known {
                    id: row.get(1)?,
                    size: row.get(2)?,
                    modified_at: row.get(3)?,
                    state: row.get(4)?,
                },
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn insert_file(&self, folder: i64, file: &Found) -> Result<()> {
        self.0
            .prepare_cached(
                "INSERT INTO files (folder_id, name, display_name, extension, media, size,
                                    modified_at, created_at, ntfs_id, state, filename_date)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            )?
            .execute(params![
                folder,
                key_bytes(&file.name),
                file.name.to_string_lossy(),
                file.extension,
                file.media.as_str(),
                file.size,
                file.modified_at,
                file.created_at,
                file.identity,
                if file.online { "online" } else { "present" },
                omnivia_core::date::from_file_name(&file.name.to_string_lossy()),
            ])?;
        Ok(())
    }

    /// Les bases d’avant l’étape 04 n’ont pas lu les dates des noms.
    pub(crate) fn fill_filename_dates(&self) -> Result<()> {
        let done: bool = self.0.query_row(
            "SELECT EXISTS (SELECT 1 FROM settings WHERE key = 'filename_dates')",
            [],
            |r| r.get(0),
        )?;
        if done {
            return Ok(());
        }
        let names: Vec<(i64, String)> = {
            let mut statement = self.0.prepare("SELECT id, display_name FROM files")?;
            let rows = statement.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        self.begin()?;
        for (id, name) in names {
            self.0
                .prepare_cached("UPDATE files SET filename_date = ?2 WHERE id = ?1")?
                .execute(params![id, omnivia_core::date::from_file_name(&name)])?;
        }
        self.0.execute(
            "INSERT INTO settings (key, value) VALUES ('filename_dates', '1')",
            [],
        )?;
        self.commit()
    }

    /// Le contenu a changé : il sera relu.
    pub fn update_file(&self, id: i64, file: &Found) -> Result<()> {
        self.0
            .prepare_cached(
                "UPDATE files SET size = ?2, modified_at = ?3, created_at = ?4, ntfs_id = ?5,
                        state = ?6, error = NULL, missing_run = NULL,
                        previous_hash = COALESCE(
                            (SELECT hash FROM contents WHERE id = files.content_id),
                            previous_hash),
                        content_id = NULL
                 WHERE id = ?1",
            )?
            .execute(params![
                id,
                file.size,
                file.modified_at,
                file.created_at,
                file.identity,
                if file.online { "online" } else { "present" },
            ])?;
        Ok(())
    }

    /// Fichier inchangé qui retrouve un état normal (réapparu, ou à réessayer).
    pub fn restore_file(&self, id: i64, online: bool) -> Result<()> {
        self.0
            .prepare_cached(
                "UPDATE files SET state = ?2, error = NULL, missing_run = NULL WHERE id = ?1",
            )?
            .execute(params![id, if online { "online" } else { "present" }])?;
        Ok(())
    }

    pub fn mark_missing(&self, id: i64, run: i64) -> Result<()> {
        self.0
            .prepare_cached(
                "UPDATE files SET state = 'missing', missing_run = ?2
                 WHERE id = ?1 AND state <> 'missing'",
            )?
            .execute(params![id, run])?;
        Ok(())
    }

    /// Un dossier a disparu : tout ce qu’il contenait est absent.
    pub fn mark_subtree_missing(&self, folder: i64, run: i64) -> Result<()> {
        self.0
            .prepare_cached(
                "WITH RECURSIVE sub (id) AS (
                     SELECT ?1 UNION ALL
                     SELECT folders.id FROM folders JOIN sub ON folders.parent_id = sub.id)
                 UPDATE files SET state = 'missing', missing_run = ?2
                 WHERE folder_id IN sub AND state <> 'missing'",
            )?
            .execute(params![folder, run])?;
        Ok(())
    }

    /// Fichiers disparus à un endroit et apparus à un autre : la même ligne suit
    /// le fichier (renommage ou déplacement depuis Windows).
    pub fn reconcile_moves(&self) -> Result<u64> {
        let pairs: Vec<(i64, i64)> = {
            let mut statement = self.0.prepare(
                "SELECT old.id, new.id FROM files old JOIN files new
                   ON new.ntfs_id = old.ntfs_id AND new.size = old.size
                  AND new.modified_at = old.modified_at AND new.id > old.id
                 WHERE old.state = 'missing' AND new.state <> 'missing'
                 ORDER BY old.id, new.id DESC",
            )?;
            let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let mut moved = 0;
        let mut taken = std::collections::HashSet::new();
        for (old, new) in pairs {
            if !taken.contains(&old) && !taken.contains(&new) {
                self.take_location(old, new)?;
                taken.extend([old, new]);
                moved += 1;
            }
        }
        Ok(moved)
    }

    /// La ligne `old` prend l’emplacement de `new`, qui disparaît.
    fn take_location(&self, old: i64, new: i64) -> Result<()> {
        type Location = (
            i64,
            Vec<u8>,
            String,
            String,
            String,
            i64,
            i64,
            Option<i64>,
            Option<Vec<u8>>,
            String,
            Option<i64>,
        );
        let l: Location = self.0.query_row(
            "SELECT folder_id, name, display_name, extension, media, size, modified_at,
                    created_at, ntfs_id, state, content_id
             FROM files WHERE id = ?1",
            [new],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                ))
            },
        )?;
        let filename_date = omnivia_core::date::from_file_name(&l.2);
        // Marqué entre-temps sous sa nouvelle ligne : le favori suit.
        self.0.execute(
            "UPDATE OR IGNORE favorites SET file_id = ?1 WHERE file_id = ?2",
            [old, new],
        )?;
        self.0.execute("DELETE FROM files WHERE id = ?1", [new])?;
        self.0.execute(
            "UPDATE files SET folder_id = ?2, name = ?3, display_name = ?4, extension = ?5,
                    media = ?6, size = ?7, modified_at = ?8, created_at = ?9, ntfs_id = ?10,
                    state = ?11, content_id = COALESCE(?12, content_id),
                    error = NULL, missing_run = NULL, filename_date = ?13
             WHERE id = ?1",
            params![
                old,
                l.0,
                l.1,
                l.2,
                l.3,
                l.4,
                l.5,
                l.6,
                l.7,
                l.8,
                l.9,
                l.10,
                filename_date
            ],
        )?;
        Ok(())
    }

    /// Retire les fichiers déjà absents lors d’une analyse complète précédente,
    /// seulement pour les emplacements que celle-ci vient de parcourir.
    pub fn purge_missing(&self, root: i64, run: i64) -> Result<usize> {
        Ok(self.0.execute(
            "DELETE FROM files WHERE state = 'missing' AND missing_run < ?2
             AND folder_id IN (SELECT id FROM folders WHERE root_id = ?1)",
            params![root, run],
        )?)
    }

    /// Supprime un dossier disparu dès qu’il ne porte plus aucune ligne.
    pub fn drop_folder_if_empty(&self, folder: i64) -> Result<()> {
        self.0
            .prepare_cached(
                "WITH RECURSIVE sub (id) AS (
                     SELECT ?1 UNION ALL
                     SELECT folders.id FROM folders JOIN sub ON folders.parent_id = sub.id)
                 DELETE FROM folders WHERE id = ?1
                 AND NOT EXISTS (SELECT 1 FROM files WHERE folder_id IN sub)",
            )?
            .execute([folder])?;
        Ok(())
    }

    /// Oublie tout ce que les exclusions couvrent. Aucun fichier n’est touché.
    pub fn purge_excluded(&self, matcher: &Matcher) -> Result<()> {
        let roots: HashMap<i64, PathBuf> = {
            let mut statement = self.0.prepare("SELECT id, path FROM roots")?;
            let rows = statement.query_map([], |row| {
                Ok((row.get(0)?, paths::decode(&row.get::<_, Vec<u8>>(1)?)))
            })?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let folders: Vec<(i64, i64, PathBuf, String)> = {
            let mut statement = self
                .0
                .prepare("SELECT id, root_id, rel_path, name FROM folders")?;
            let rows = statement.query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    paths::decode(&row.get::<_, Vec<u8>>(2)?),
                    row.get(3)?,
                ))
            })?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        for (id, root, relative, name) in &folders {
            let Some(base) = roots.get(root) else {
                continue;
            };
            let below_root = !relative.as_os_str().is_empty();
            let path = if below_root {
                base.join(relative)
            } else {
                base.clone()
            };
            if matcher.excludes_path(&path.to_string_lossy())
                || (below_root && matcher.excludes_name(name))
            {
                // La cascade emporte sous-dossiers et fichiers.
                self.0.execute("DELETE FROM folders WHERE id = ?1", [id])?;
            }
        }
        let files: Vec<(i64, String, String)> = {
            let mut statement = self
                .0
                .prepare("SELECT id, display_name, extension FROM files")?;
            let rows =
                statement.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?)))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        for (id, name, extension) in files {
            if matcher.excludes_name(&name) || matcher.excludes_extension(&extension) {
                self.0.execute("DELETE FROM files WHERE id = ?1", [id])?;
            }
        }
        if matcher.has_files() {
            let paths: Vec<(i64, PathBuf)> = {
                let mut statement = self.0.prepare(&format!(
                    "SELECT f.id, r.path, d.rel_path, f.name FROM {FILES_WITH_ROOT}"
                ))?;
                let rows = statement.query_map([], |r| {
                    let part = |i| r.get::<_, Vec<u8>>(i).map(|bytes| paths::decode(&bytes));
                    Ok((r.get(0)?, part(1)?.join(part(2)?).join(part(3)?)))
                })?;
                rows.collect::<rusqlite::Result<_>>()?
            };
            for (id, path) in paths {
                if matcher.excludes_path(&path.to_string_lossy()) {
                    self.0.execute("DELETE FROM files WHERE id = ?1", [id])?;
                }
            }
        }
        Ok(())
    }

    pub fn delete_orphan_contents(&self) -> Result<()> {
        self.0.execute(
            "DELETE FROM contents WHERE NOT EXISTS
                 (SELECT 1 FROM files WHERE files.content_id = contents.id)",
            [],
        )?;
        Ok(())
    }

    /// Fichiers dont le contenu reste à lire, après l’identifiant `after`.
    pub fn pending_files(&self, after: i64, limit: u32) -> Result<Vec<Pending>> {
        let mut statement = self.0.prepare_cached(
            "SELECT f.id, r.path, d.rel_path, f.name, f.media, f.size, f.modified_at
             FROM files f JOIN folders d ON d.id = f.folder_id JOIN roots r ON r.id = d.root_id
             WHERE f.content_id IS NULL AND f.state = 'present' AND r.enabled = 1 AND f.id > ?1
             ORDER BY f.id LIMIT ?2",
        )?;
        let rows = statement.query_map(params![after, limit], |row| {
            let mut path = paths::decode(&row.get::<_, Vec<u8>>(1)?);
            let relative = paths::decode(&row.get::<_, Vec<u8>>(2)?);
            if !relative.as_os_str().is_empty() {
                path.push(relative);
            }
            path.push(paths::decode(&row.get::<_, Vec<u8>>(3)?));
            Ok(Pending {
                id: row.get(0)?,
                path,
                media: Media::parse(&row.get::<_, String>(4)?),
                size: row.get(5)?,
                modified_at: row.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Rattache un fichier à son contenu. Si ce contenu avait disparu ailleurs,
    /// il s’agit d’un déplacement entre volumes.
    pub fn set_content(&self, file: &Pending, hash: &[u8], metadata: &Metadata) -> Result<()> {
        // Retiré de l’index pendant la lecture (déplacé ou supprimé) : rien à écrire.
        let Some(previous) = self
            .0
            .prepare_cached("SELECT previous_hash FROM files WHERE id = ?1")?
            .query_row([file.id], |row| row.get::<_, Option<Vec<u8>>>(0))
            .optional()?
        else {
            return Ok(());
        };
        let content: i64 = self
            .0
            .prepare_cached(
                "INSERT INTO contents (hash, size, media, width, height, duration_ms,
                                       orientation, embedded_date, metadata)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT (hash) DO UPDATE SET size = excluded.size
                 RETURNING id",
            )?
            .query_row(
                params![
                    hash,
                    file.size,
                    file.media.as_str(),
                    metadata.width,
                    metadata.height,
                    metadata.duration_ms,
                    metadata.orientation,
                    metadata.embedded_date,
                    metadata.details,
                ],
                |row| row.get(0),
            )?;
        if let Some(previous) = previous.filter(|p| p != hash) {
            self.carry_annotation(&previous, hash)?;
        }
        self.0
            .prepare_cached(
                "UPDATE files SET content_id = ?2, error = NULL, previous_hash = NULL WHERE id = ?1",
            )?
            .execute(params![file.id, content])?;
        let gone: Option<i64> = self
            .0
            .prepare_cached(
                "SELECT id FROM files WHERE content_id = ?1 AND state = 'missing' AND id < ?2",
            )?
            .query_row(params![content, file.id], |row| row.get(0))
            .optional()?;
        if let Some(old) = gone {
            self.take_location(old, file.id)?;
        }
        Ok(())
    }

    pub fn set_file_error(&self, id: i64, code: &str) -> Result<()> {
        self.0.execute(
            "UPDATE files SET state = 'error', error = ?2 WHERE id = ?1",
            params![id, code],
        )?;
        Ok(())
    }

    pub fn summary(&self) -> Result<Summary> {
        let mut summary = self.0.query_row(
            &format!(
                "SELECT COALESCE(SUM(f.media = 'image' AND {VISIBLE}), 0),
                        COALESCE(SUM(f.media = 'video' AND {VISIBLE}), 0),
                        COALESCE(SUM(f.media = 'audio' AND {VISIBLE}), 0),
                        COALESCE(SUM(CASE WHEN {VISIBLE} THEN f.size END), 0),
                        COALESCE(SUM(f.content_id IS NULL AND f.state = 'present' AND r.enabled), 0),
                        COALESCE(SUM(f.state = 'missing' AND r.enabled), 0),
                        COALESCE(SUM(f.state = 'online' AND r.enabled), 0),
                        COALESCE(SUM(f.state = 'error' AND r.enabled), 0)
                 FROM {FILES_WITH_ROOT}"
            ),
            [],
            |r| {
                Ok(Summary {
                    images: r.get(0)?,
                    videos: r.get(1)?,
                    audios: r.get(2)?,
                    bytes: r.get(3)?,
                    pending: r.get(4)?,
                    missing: r.get(5)?,
                    online: r.get(6)?,
                    errors: r.get(7)?,
                    ..Summary::default()
                })
            },
        )?;
        summary.duplicates = self.0.query_row(
            &format!(
                "SELECT COUNT(*) FROM (SELECT 1 FROM {FILES_WITH_ROOT}
                 WHERE {VISIBLE} AND f.content_id IS NOT NULL
                 GROUP BY f.content_id HAVING COUNT(*) > 1)"
            ),
            [],
            |r| r.get(0),
        )?;
        summary.denied_folders = self.0.query_row(
            "SELECT COUNT(*) FROM folders d JOIN roots r ON r.id = d.root_id
             WHERE d.state = 'denied' AND r.enabled = 1",
            [],
            |r| r.get(0),
        )?;
        Ok(summary)
    }

    /// (parent, nom, fichiers directs) de chaque dossier visible.
    fn folder_counts(&self) -> Result<Folders> {
        let mut statement = self.0.prepare(
            "SELECT d.id, d.parent_id, CASE WHEN d.parent_id IS NULL THEN r.display ELSE d.name END,
                    (SELECT COUNT(*) FROM files f WHERE f.folder_id = d.id AND f.state <> 'missing')
             FROM folders d JOIN roots r ON r.id = d.root_id WHERE r.enabled = 1",
        )?;
        let rows =
            statement.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?))))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// De même, sous-dossiers compris.
    pub(crate) fn folder_totals(&self) -> Result<Folders> {
        let mut folders = self.folder_counts()?;
        add_to_parents(&mut folders);
        Ok(folders)
    }

    /// Un dossier vu comme un album. `None` : les emplacements eux-mêmes.
    /// Les dossiers sans média, à tous les niveaux, sont masqués.
    pub fn album(&self, folder: Option<i64>, offset: i64, limit: i64) -> Result<Album> {
        let mut folders = self.folder_counts()?;
        let covers = self.covers(&folders)?;
        let custom_cover = folder.is_some_and(|id| covers.get(&id).is_some_and(|c| c.2));
        add_to_parents(&mut folders);
        let mut children: Vec<AlbumFolder> = folders
            .iter()
            .filter(|(_, (parent, _, count))| *parent == folder && *count > 0)
            .map(|(id, (_, name, count))| AlbumFolder {
                id: *id,
                name: name.clone(),
                count: *count,
                cover: covers.get(id).map(|c| (c.0, c.1)),
            })
            .collect();
        children.sort_by_cached_key(|f| (omnivia_core::text::sort_key(&f.name), f.id));

        let mut trail = Vec::new();
        let mut current = folder;
        while let Some((id, (parent, name, _))) =
            current.and_then(|id| folders.get(&id).map(|entry| (id, entry)))
        {
            trail.push((id, name.clone()));
            current = *parent;
        }
        trail.reverse();

        let (mut files, mut total_files) = (Vec::new(), 0);
        if let Some(folder) = folder {
            total_files = self.0.query_row(
                &format!(
                    "SELECT COUNT(*) FROM {FILES_WITH_ROOT} WHERE f.folder_id = ?1 AND {VISIBLE}"
                ),
                [folder],
                |r| r.get(0),
            )?;
            let mut statement = self.0.prepare(&format!(
                "SELECT f.id, f.display_name, f.media, f.size, f.modified_at / 1000000000,
                        c.embedded_date, f.state
                 FROM {FILES_WITH_ROOT} LEFT JOIN contents c ON c.id = f.content_id
                 WHERE f.folder_id = ?1 AND {VISIBLE}
                 ORDER BY f.display_name COLLATE NOCASE, f.id LIMIT ?2 OFFSET ?3"
            ))?;
            let rows = statement.query_map(params![folder, limit, offset], |r| {
                Ok(AlbumFile {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    media: Media::parse(&r.get::<_, String>(2)?),
                    size: r.get(3)?,
                    modified: r.get(4)?,
                    date_taken: r.get(5)?,
                    state: r.get(6)?,
                })
            })?;
            files = rows.collect::<rusqlite::Result<_>>()?;
        }
        Ok(Album {
            trail,
            folders: children,
            files,
            total_files,
            custom_cover,
        })
    }

    pub fn problems(&self, limit: i64) -> Result<Vec<Problem>> {
        let mut statement = self.0.prepare(&format!(
            "SELECT r.path, d.rel_path, f.name,
                    CASE f.state WHEN 'online' THEN 'online' ELSE f.error END
             FROM {FILES_WITH_ROOT} WHERE r.enabled = 1 AND f.state IN ('online', 'error')
             UNION ALL
             SELECT r.path, d.rel_path, NULL, 'denied'
             FROM folders d JOIN roots r ON r.id = d.root_id
             WHERE r.enabled = 1 AND d.state = 'denied'
             LIMIT ?1"
        ))?;
        let rows = statement.query_map([limit], |r| {
            let mut path = paths::decode(&r.get::<_, Vec<u8>>(0)?);
            let relative = paths::decode(&r.get::<_, Vec<u8>>(1)?);
            if !relative.as_os_str().is_empty() {
                path.push(relative);
            }
            if let Some(name) = r.get::<_, Option<Vec<u8>>>(2)? {
                path.push(paths::decode(&name));
            }
            Ok(Problem {
                path: path.to_string_lossy().into_owned(),
                code: r
                    .get::<_, Option<String>>(3)?
                    .unwrap_or_else(|| "unreadable".into()),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
