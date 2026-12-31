//! Requêtes de consultation et d’organisation : bibliothèque sans doublon
//! d’affichage, fiche d’un média, couvertures, doublons et saisies.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use omnivia_core::location::path_key;
use omnivia_core::media::Media;
use omnivia_core::settings::{DatePriority, Settings};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::index::{FILES_WITH_ROOT, VISIBLE};
use crate::{paths, Error, Result, Store};

/// Ce que l’utilisateur a saisi dans Omnivia, sans toucher au fichier.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Annotation {
    pub title: Option<String>,
    pub author: Option<String>,
    pub description: Option<String>,
    pub comment: Option<String>,
    pub date: Option<String>,
}

/// Une entrée par contenu.
#[derive(Debug, Serialize)]
pub struct Item {
    pub id: i64,
    pub name: String,
    pub media: Media,
    pub size: i64,
    /// Date retenue et sa source : `user`, `embedded`, `filename` ou `modified`.
    pub date: String,
    pub source: String,
    pub title: Option<String>,
    pub copies: i64,
    /// Secondes : sert aussi à renouveler la miniature.
    pub modified: i64,
    pub state: String,
}

#[derive(Debug, Serialize)]
pub struct Page {
    pub items: Vec<Item>,
    pub total: i64,
}

#[derive(Debug, Serialize, Clone)]
pub struct Location {
    pub id: i64,
    pub path: String,
    pub name: String,
    /// Vrai si deux chemins mènent au même fichier physique : ce n’est pas une copie.
    pub same_physical_file: bool,
}

#[derive(Debug, Serialize)]
pub struct Dates {
    pub used: String,
    pub source: String,
    pub user: Option<String>,
    pub embedded: Option<String>,
    pub filename: Option<String>,
    pub modified: String,
    pub created: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Detail {
    pub id: i64,
    pub name: String,
    pub media: Media,
    pub size: i64,
    pub state: String,
    pub modified: i64,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub duration_ms: Option<i64>,
    /// Faux tant que le contenu n’a pas été lu : ni doublons ni saisie.
    pub analyzed: bool,
    /// Album physique du fichier affiché.
    pub folder: i64,
    pub annotation: Annotation,
    pub dates: Dates,
    /// Tous les emplacements du même contenu, celui affiché compris.
    pub locations: Vec<Location>,
    /// Fichiers de même nom mais de contenu différent : ce ne sont pas des copies.
    pub homonyms: Vec<Location>,
    #[serde(skip)]
    pub path: PathBuf,
}

#[derive(Debug, Serialize)]
pub struct DuplicateGroup {
    /// Identifiant de l’un des fichiers, pour désigner le groupe.
    pub id: i64,
    pub size: i64,
    pub media: Media,
    pub modified: i64,
    pub locations: Vec<Location>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Decision {
    Kept,
    Ignored,
}

/// Un album dans la liste de choix d’un déplacement.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Folder {
    pub id: i64,
    /// Profondeur sous l’emplacement.
    pub depth: i64,
    pub name: String,
}

/// Un fichier tel que les opérations en ont besoin.
#[derive(Debug, Clone)]
pub struct FileRecord {
    pub id: i64,
    pub folder: i64,
    pub path: PathBuf,
    pub size: i64,
    pub modified_at: i64,
    pub media: Media,
    pub state: String,
    pub hash: Option<Vec<u8>>,
    pub identity: Option<Vec<u8>>,
}

/// (parent, nom, nombre de fichiers) de chaque dossier.
pub(crate) type Folders = HashMap<i64, (Option<i64>, String, i64)>;

/// La date lue dans un nom vaut pour toutes les copies du même contenu : celle
/// du fichier `f` d’abord, sinon celle d’une autre copie.
pub(crate) const NAME_DATE: &str =
    "COALESCE(f.filename_date, (SELECT MIN(s.filename_date) FROM files s
     WHERE s.content_id = f.content_id AND s.state <> 'missing'))";

const LOCAL: &str = "'%Y-%m-%d %H:%M:%S'";

/// Expression SQL de la date retenue et de sa source, pour la ligne `f`, `c`, `a`.
pub(crate) fn date_columns(settings: &Settings, filename: &str) -> (String, String) {
    let modified =
        format!("strftime({LOCAL}, f.modified_at / 1000000000, 'unixepoch', 'localtime')");
    let filename = if settings.date_from_name {
        filename
    } else {
        "NULL"
    };
    let mut order = [("c.embedded_date", "embedded"), (filename, "filename")];
    if settings.date_priority == DatePriority::Filename {
        order.reverse();
    }
    let [(first, first_name), (second, second_name)] = order;
    (
        format!("COALESCE(a.date, {first}, {second}, {modified})"),
        format!(
            "CASE WHEN a.date IS NOT NULL THEN 'user' WHEN {first} IS NOT NULL THEN '{first_name}' \
             WHEN {second} IS NOT NULL THEN '{second_name}' ELSE 'modified' END"
        ),
    )
}

fn path_of(root: &[u8], relative: &[u8], name: &[u8]) -> PathBuf {
    let mut path = paths::decode(root);
    let relative = paths::decode(relative);
    if !relative.as_os_str().is_empty() {
        path.push(relative);
    }
    path.push(paths::decode(name));
    path
}

impl Store {
    /// Bibliothèque générale d’un type de média, la plus récente d’abord.
    pub fn library(&self, media: Media, offset: i64, limit: i64) -> Result<Page> {
        let settings = self.settings()?;
        let (date, source) = date_columns(&settings, NAME_DATE);
        // Parmi des copies, on montre celle dont le nom porte la date.
        let shown = if settings.date_from_name {
            "COALESCE(MIN(CASE WHEN f.filename_date IS NOT NULL THEN f.id END), MIN(f.id))"
        } else {
            "MIN(f.id)"
        };
        let grouped = format!(
            "SELECT {shown} AS rep, COUNT(*) AS copies
             FROM {FILES_WITH_ROOT} WHERE {VISIBLE} AND f.media = ?1
             GROUP BY COALESCE(f.content_id, -f.id)"
        );
        let total = self.0.query_row(
            &format!("SELECT COUNT(*) FROM ({grouped})"),
            [media.as_str()],
            |r| r.get(0),
        )?;
        let mut statement = self.0.prepare(&format!(
            "SELECT f.id, f.display_name, f.size, {date} AS date, {source}, a.title, g.copies,
                    f.modified_at / 1000000000, f.state
             FROM ({grouped}) g JOIN files f ON f.id = g.rep
             LEFT JOIN contents c ON c.id = f.content_id
             LEFT JOIN annotations a ON a.hash = c.hash
             ORDER BY date DESC, f.display_name COLLATE NOCASE, f.id LIMIT ?2 OFFSET ?3"
        ))?;
        let rows = statement.query_map(params![media.as_str(), limit, offset], |r| {
            Ok(Item {
                id: r.get(0)?,
                name: r.get(1)?,
                media,
                size: r.get(2)?,
                date: r.get(3)?,
                source: r.get(4)?,
                title: r.get(5)?,
                copies: r.get(6)?,
                modified: r.get(7)?,
                state: r.get(8)?,
            })
        })?;
        Ok(Page {
            items: rows.collect::<rusqlite::Result<_>>()?,
            total,
        })
    }

    /// Fichiers tirés au hasard pour l’accueil : identifiant et moment de
    /// modification. Une seule piste par album, pour varier les pochettes.
    pub fn mosaic(&self, media: Media, limit: i64) -> Result<Vec<(i64, i64)>> {
        let mut statement = self.0.prepare(&format!(
            "SELECT id, modified FROM (
                 SELECT MIN(f.id) AS id, f.modified_at / 1000000000 AS modified
                 FROM {FILES_WITH_ROOT} LEFT JOIN contents c ON c.id = f.content_id
                 WHERE {VISIBLE} AND f.media = ?1 AND f.state = 'present'
                 GROUP BY COALESCE(CASE WHEN f.media = 'audio' THEN
                     (SELECT -a.rowid FROM artworks a WHERE a.hash = c.hash) END,
                     CASE WHEN f.media = 'audio' THEN
                         f.folder_id || ' ' || json_extract(c.metadata, '$.album') END,
                     'c' || f.content_id, 'f' || f.id))
             ORDER BY RANDOM() LIMIT ?2"
        ))?;
        let rows = statement.query_map(params![media.as_str(), limit], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn file(&self, id: i64) -> Result<FileRecord> {
        self.0
            .query_row(
                &format!(
                    "SELECT f.folder_id, r.path, d.rel_path, f.name, f.size, f.modified_at, f.media,
                            f.state, c.hash, f.ntfs_id
                     FROM {FILES_WITH_ROOT} LEFT JOIN contents c ON c.id = f.content_id
                     WHERE f.id = ?1 AND {VISIBLE}"
                ),
                [id],
                |r| {
                    Ok(FileRecord {
                        id,
                        folder: r.get(0)?,
                        path: path_of(
                            &r.get::<_, Vec<u8>>(1)?,
                            &r.get::<_, Vec<u8>>(2)?,
                            &r.get::<_, Vec<u8>>(3)?,
                        ),
                        size: r.get(4)?,
                        modified_at: r.get(5)?,
                        media: Media::parse(&r.get::<_, String>(6)?),
                        state: r.get(7)?,
                        hash: r.get(8)?,
                        identity: r.get(9)?,
                    })
                },
            )
            .optional()?
            .ok_or(Error::NotFound)
    }

    /// Fichier visible enregistré à ce chemin et lisible sur place (pas « en ligne »).
    pub fn find_file(&self, path: &Path) -> Result<Option<i64>> {
        let key = |path: &Path| path_key(&path.to_string_lossy(), cfg!(windows));
        let wanted = key(path);
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let mut statement = self.0.prepare(&format!(
            "SELECT f.id, r.path, d.rel_path, f.name FROM {FILES_WITH_ROOT}
             WHERE {VISIBLE} AND f.state <> 'online' AND f.display_name = ?1 COLLATE NOCASE"
        ))?;
        let mut rows = statement.query([name])?;
        while let Some(r) = rows.next()? {
            let found = path_of(
                &r.get::<_, Vec<u8>>(1)?,
                &r.get::<_, Vec<u8>>(2)?,
                &r.get::<_, Vec<u8>>(3)?,
            );
            if key(&found) == wanted {
                return Ok(Some(r.get(0)?));
            }
        }
        Ok(None)
    }

    /// Fichiers visibles répondant à `condition`, avec leur identité physique.
    fn locations(
        &self,
        condition: &str,
        values: impl rusqlite::Params,
    ) -> Result<Vec<(Location, Option<Vec<u8>>)>> {
        let mut statement = self.0.prepare(&format!(
            "SELECT f.id, r.path, d.rel_path, f.name, f.display_name, f.ntfs_id
             FROM {FILES_WITH_ROOT} WHERE {VISIBLE} AND {condition} ORDER BY f.id LIMIT 500"
        ))?;
        let rows = statement.query_map(values, |r| {
            let path = path_of(
                &r.get::<_, Vec<u8>>(1)?,
                &r.get::<_, Vec<u8>>(2)?,
                &r.get::<_, Vec<u8>>(3)?,
            );
            Ok((
                Location {
                    id: r.get(0)?,
                    path: path.to_string_lossy().into_owned(),
                    name: r.get(4)?,
                    same_physical_file: false,
                },
                r.get(5)?,
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Signale les chemins qui désignent un seul et même fichier.
    fn mark_physical(found: Vec<(Location, Option<Vec<u8>>)>) -> Vec<Location> {
        let mut count: HashMap<Vec<u8>, usize> = HashMap::new();
        for identity in found.iter().filter_map(|(_, i)| i.as_ref()) {
            *count.entry(identity.clone()).or_default() += 1;
        }
        found
            .into_iter()
            .map(|(mut location, identity)| {
                location.same_physical_file =
                    identity.is_some_and(|i| count.get(&i).is_some_and(|n| *n > 1));
                location
            })
            .collect()
    }

    pub fn detail(&self, id: i64) -> Result<Detail> {
        let record = self.file(id)?;
        let settings = self.settings()?;
        let (date, source) = date_columns(&settings, NAME_DATE);
        let mut detail = self.0.query_row(
            &format!(
                "SELECT f.display_name, c.width, c.height, c.duration_ms, a.title, a.author,
                        a.description, a.comment, a.date, c.embedded_date, {NAME_DATE},
                        strftime({LOCAL}, f.modified_at / 1000000000, 'unixepoch', 'localtime'),
                        strftime({LOCAL}, f.created_at, 'unixepoch', 'localtime'),
                        {date}, {source}
                 FROM files f LEFT JOIN contents c ON c.id = f.content_id
                 LEFT JOIN annotations a ON a.hash = c.hash WHERE f.id = ?1"
            ),
            [id],
            |r| {
                let annotation = Annotation {
                    title: r.get(4)?,
                    author: r.get(5)?,
                    description: r.get(6)?,
                    comment: r.get(7)?,
                    date: r.get(8)?,
                };
                Ok(Detail {
                    id,
                    name: r.get(0)?,
                    media: record.media,
                    size: record.size,
                    state: record.state.clone(),
                    modified: record.modified_at / 1_000_000_000,
                    width: r.get(1)?,
                    height: r.get(2)?,
                    duration_ms: r.get(3)?,
                    analyzed: record.hash.is_some(),
                    folder: record.folder,
                    dates: Dates {
                        user: annotation.date.clone(),
                        embedded: r.get(9)?,
                        filename: r.get(10)?,
                        modified: r.get(11)?,
                        created: r.get(12)?,
                        used: r.get(13)?,
                        source: r.get(14)?,
                    },
                    annotation,
                    locations: Vec::new(),
                    homonyms: Vec::new(),
                    path: record.path.clone(),
                })
            },
        )?;
        detail.locations = Self::mark_physical(match &record.hash {
            Some(hash) => self.locations(
                "f.content_id = (SELECT id FROM contents WHERE hash = ?1)",
                [hash],
            )?,
            None => self.locations("f.id = ?1", [id])?,
        });
        if let Some(hash) = &record.hash {
            detail.homonyms = Self::mark_physical(self.locations(
                // Un homonyme de l’une des copies suffit.
                "f.display_name COLLATE NOCASE IN (
                     SELECT s.display_name FROM files s JOIN contents k ON k.id = s.content_id
                     WHERE k.hash = ?1 AND s.state <> 'missing')
                 AND f.content_id IS NOT NULL
                 AND f.content_id <> (SELECT id FROM contents WHERE hash = ?1)",
                [hash],
            )?);
        }
        Ok(detail)
    }

    /// Enregistre la saisie pour le contenu du fichier. Des champs vides l’effacent.
    pub fn set_annotation(&self, id: i64, annotation: &Annotation) -> Result<()> {
        let hash = self.file(id)?.hash.ok_or(Error::NotAnalyzed)?;
        let clean = |value: &Option<String>| {
            value
                .as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(|v| v.chars().take(4000).collect::<String>())
        };
        let date = match clean(&annotation.date) {
            Some(date) => Some(omnivia_core::date::normalize(&date).ok_or(Error::Invalid)?),
            None => None,
        };
        let values = [
            clean(&annotation.title),
            clean(&annotation.author),
            clean(&annotation.description),
            clean(&annotation.comment),
            date,
        ];
        if values.iter().all(Option::is_none) {
            self.0
                .execute("DELETE FROM annotations WHERE hash = ?1", [hash])?;
            return Ok(());
        }
        let [title, author, description, comment, date] = values;
        self.0.execute(
            "INSERT OR REPLACE INTO annotations (hash, title, author, description, comment, date)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![hash, title, author, description, comment, date],
        )?;
        Ok(())
    }

    /// Saisies, pochette et écoutes d’un ancien contenu valent pour le nouveau, s’il n’en a pas.
    pub fn carry_annotation(&self, from: &[u8], to: &[u8]) -> Result<()> {
        self.0.execute(
            "INSERT OR IGNORE INTO annotations (hash, title, author, description, comment, date)
             SELECT ?2, title, author, description, comment, date FROM annotations WHERE hash = ?1",
            params![from, to],
        )?;
        for sql in [
            "INSERT OR IGNORE INTO artworks (hash, image, changed)
             SELECT ?2, image, changed FROM artworks WHERE hash = ?1",
            "INSERT OR IGNORE INTO plays (hash, count)
             SELECT ?2, count FROM plays WHERE hash = ?1",
        ] {
            self.0.execute(sql, params![from, to])?;
        }
        Ok(())
    }

    /// Image choisie comme couverture ; `None` revient au choix automatique.
    pub fn set_cover(&self, folder: i64, file: Option<i64>) -> Result<()> {
        let Some(file) = file else {
            self.0
                .execute("DELETE FROM folder_covers WHERE folder_id = ?1", [folder])?;
            return Ok(());
        };
        let record = self.file(file)?;
        let inside: bool = self.0.query_row(
            "WITH RECURSIVE up (id) AS (
                 SELECT ?1 UNION ALL
                 SELECT folders.parent_id FROM folders JOIN up ON folders.id = up.id
                 WHERE folders.parent_id IS NOT NULL)
             SELECT EXISTS (SELECT 1 FROM up WHERE id = ?2)",
            params![record.folder, folder],
            |r| r.get(0),
        )?;
        if !inside || record.media != Media::Image {
            return Err(Error::Invalid);
        }
        self.0.execute(
            "INSERT OR REPLACE INTO folder_covers (folder_id, file_id) VALUES (?1, ?2)",
            params![folder, file],
        )?;
        Ok(())
    }

    /// Couverture de chaque dossier : choisie, sinon première image du dossier,
    /// sinon celle de son premier sous-dossier. Valeur : (fichier, date, choisie).
    pub(crate) fn covers(&self, folders: &Folders) -> Result<HashMap<i64, (i64, i64, bool)>> {
        let mut covers: HashMap<i64, (i64, i64, bool)> = HashMap::new();
        {
            let mut statement = self.0.prepare(
                "SELECT folder_id, id, modified_at / 1000000000 FROM files
                 WHERE media = 'image' AND state IN ('present', 'online')
                 ORDER BY folder_id, display_name COLLATE NOCASE, id",
            )?;
            let mut rows = statement.query([])?;
            while let Some(row) = rows.next()? {
                covers
                    .entry(row.get(0)?)
                    .or_insert((row.get(1)?, row.get(2)?, false));
            }
        }
        let mut order: Vec<_> = folders.iter().collect();
        order.sort_by_cached_key(|(id, (_, name, _))| (omnivia_core::text::sort_key(name), **id));
        let direct: Vec<(i64, (i64, i64, bool))> = order
            .iter()
            .filter_map(|(id, _)| covers.get(*id).map(|c| (**id, *c)))
            .collect();
        for (folder, cover) in direct {
            let mut parent = folders.get(&folder).and_then(|f| f.0);
            while let Some(id) = parent {
                covers.entry(id).or_insert(cover);
                parent = folders.get(&id).and_then(|f| f.0);
            }
        }
        let mut statement = self.0.prepare(
            "SELECT v.folder_id, f.id, f.modified_at / 1000000000 FROM folder_covers v
             JOIN files f ON f.id = v.file_id WHERE f.state <> 'missing'",
        )?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            covers.insert(row.get(0)?, (row.get(1)?, row.get(2)?, true));
        }
        Ok(covers)
    }

    /// Une couverture suit son dossier renommé : l’image choisie est partie avec
    /// lui, on reporte le choix sur le dossier qui l’héberge au même niveau.
    pub fn follow_covers(&self) -> Result<()> {
        let moved: Vec<(i64, i64)> = {
            let mut statement = self.0.prepare(
                "WITH RECURSIVE
                 chain (cover, folder, parent) AS (
                     SELECT v.folder_id, d.id, d.parent_id FROM folder_covers v
                     JOIN files f ON f.id = v.file_id JOIN folders d ON d.id = f.folder_id
                     UNION ALL
                     SELECT chain.cover, d.id, d.parent_id FROM chain
                     JOIN folders d ON d.id = chain.parent),
                 depth (start, id, level) AS (
                     SELECT id, parent_id, 0 FROM folders
                     UNION ALL
                     SELECT depth.start, d.parent_id, depth.level + 1 FROM depth
                     JOIN folders d ON d.id = depth.id)
                 SELECT v.folder_id, chain.folder FROM folder_covers v
                 JOIN chain ON chain.cover = v.folder_id
                 WHERE NOT EXISTS (SELECT 1 FROM chain c WHERE c.cover = v.folder_id
                                   AND c.folder = v.folder_id)
                   AND NOT EXISTS (SELECT 1 FROM files f WHERE f.folder_id = v.folder_id
                                   AND f.state <> 'missing')
                   AND (SELECT MAX(level) FROM depth WHERE start = chain.folder)
                     = (SELECT MAX(level) FROM depth WHERE start = v.folder_id)",
            )?;
            let rows = statement.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        for (old, new) in moved {
            self.0.execute(
                "UPDATE OR IGNORE folder_covers SET folder_id = ?2 WHERE folder_id = ?1",
                params![old, new],
            )?;
        }
        Ok(())
    }

    /// Groupes de copies exactes. `None` : ceux qui attendent une décision.
    pub fn duplicates(
        &self,
        decision: Option<Decision>,
        limit: i64,
    ) -> Result<Vec<DuplicateGroup>> {
        let condition = match decision {
            // Un « conserver » ne vaut que pour les copies connues à ce moment.
            None => "(x.decision IS NULL OR (x.decision = 'kept' AND g.copies > x.copies))",
            Some(Decision::Kept) => "x.decision = 'kept' AND g.copies <= x.copies",
            Some(Decision::Ignored) => "x.decision = 'ignored'",
        };
        let groups: Vec<(i64, i64, i64, String, i64)> = {
            let mut statement = self.0.prepare(&format!(
                "SELECT g.content, g.rep, c.size, c.media, f.modified_at / 1000000000
                 FROM (SELECT f.content_id AS content, MIN(f.id) AS rep, COUNT(*) AS copies
                       FROM {FILES_WITH_ROOT} WHERE {VISIBLE} AND f.content_id IS NOT NULL
                       GROUP BY f.content_id HAVING COUNT(*) > 1) g
                 JOIN contents c ON c.id = g.content JOIN files f ON f.id = g.rep
                 LEFT JOIN duplicate_decisions x ON x.hash = c.hash
                 WHERE {condition} ORDER BY c.size DESC, g.content LIMIT ?1"
            ))?;
            let rows = statement.query_map([limit], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        groups
            .into_iter()
            .map(|(content, id, size, media, modified)| {
                Ok(DuplicateGroup {
                    id,
                    size,
                    media: Media::parse(&media),
                    modified,
                    locations: Self::mark_physical(self.locations("f.content_id = ?1", [content])?),
                })
            })
            .collect()
    }

    /// Mémorise (ou retire) la décision pour le contenu du fichier `id`.
    pub fn set_decision(&self, id: i64, decision: Option<Decision>) -> Result<()> {
        let hash = self.file(id)?.hash.ok_or(Error::NotAnalyzed)?;
        let Some(decision) = decision else {
            self.0
                .execute("DELETE FROM duplicate_decisions WHERE hash = ?1", [hash])?;
            return Ok(());
        };
        let copies = self
            .locations(
                "f.content_id = (SELECT id FROM contents WHERE hash = ?1)",
                [&hash],
            )?
            .len();
        let decision = match decision {
            Decision::Kept => "kept",
            Decision::Ignored => "ignored",
        };
        self.0.execute(
            "INSERT OR REPLACE INTO duplicate_decisions (hash, decision, copies) VALUES (?1, ?2, ?3)",
            params![hash, decision, i64::try_from(copies).unwrap_or(i64::MAX)],
        )?;
        Ok(())
    }

    /// Le fichier vient d’être renommé par Omnivia.
    pub fn renamed(&self, id: i64, name: &std::ffi::OsStr) -> Result<()> {
        let display = name.to_string_lossy();
        self.0.execute(
            "UPDATE files SET name = ?2, display_name = ?3, filename_date = ?4 WHERE id = ?1",
            params![
                id,
                paths::encode(std::path::Path::new(name)),
                display,
                omnivia_core::date::from_file_name(&display)
            ],
        )?;
        Ok(())
    }

    /// Tous les albums visibles, parents avant enfants, dans l’ordre des noms.
    pub fn folders(&self) -> Result<Vec<Folder>> {
        let mut statement = self.0.prepare(
            "SELECT d.id, d.parent_id, CASE WHEN d.parent_id IS NULL THEN r.display ELSE d.name END
             FROM folders d JOIN roots r ON r.id = d.root_id
             WHERE r.enabled = 1 AND d.state = 'present'",
        )?;
        let mut all = statement
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Option<i64>>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        all.sort_by_key(|(_, _, name)| omnivia_core::text::sort_key(name));
        let mut ordered = Vec::with_capacity(all.len());
        let mut pending: Vec<(i64, i64, String)> = Vec::new();
        for (id, _, name) in all.iter().rev().filter(|f| f.1.is_none()) {
            pending.push((*id, 0, name.clone()));
        }
        while let Some((id, depth, name)) = pending.pop() {
            for (child, _, name) in all.iter().rev().filter(|f| f.1 == Some(id)) {
                pending.push((*child, depth + 1, name.clone()));
            }
            ordered.push(Folder { id, depth, name });
        }
        Ok(ordered)
    }

    /// Chemin d’un album visible.
    pub fn folder_path(&self, folder: i64) -> Result<PathBuf> {
        self.0
            .query_row(
                "SELECT r.path, d.rel_path FROM folders d JOIN roots r ON r.id = d.root_id
                 WHERE d.id = ?1 AND r.enabled = 1",
                [folder],
                |r| {
                    Ok(path_of(
                        &r.get::<_, Vec<u8>>(0)?,
                        &r.get::<_, Vec<u8>>(1)?,
                        &[],
                    ))
                },
            )
            .optional()?
            .ok_or(Error::NotFound)
    }

    /// Dossier racine de l’emplacement qui contient cet album.
    pub fn root_folder(&self, folder: i64) -> Result<i64> {
        self.0
            .query_row(
                "SELECT top.id FROM folders d JOIN folders top
                 ON top.root_id = d.root_id AND top.parent_id IS NULL WHERE d.id = ?1",
                [folder],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::NotFound)
    }

    /// Le fichier vient d’être déplacé par Omnivia.
    pub fn moved(&self, id: i64, folder: i64, name: &std::ffi::OsStr) -> Result<()> {
        // Une ligne périmée portant ce nom à l’arrivée ne décrit plus rien.
        self.0.execute(
            "DELETE FROM files WHERE folder_id = ?1 AND name = ?2 AND id <> ?3",
            params![folder, paths::encode(std::path::Path::new(name)), id],
        )?;
        // En une seule requête : l’ancien nom peut être pris dans l’album d’arrivée.
        self.0.execute(
            "UPDATE files SET folder_id = ?2, name = ?3 WHERE id = ?1",
            params![id, folder, paths::encode(std::path::Path::new(name))],
        )?;
        self.renamed(id, name)
    }

    /// Le fichier vient d’être envoyé à la Corbeille.
    pub fn forget_file(&self, id: i64) -> Result<()> {
        self.0.execute("DELETE FROM files WHERE id = ?1", [id])?;
        Ok(())
    }
}
