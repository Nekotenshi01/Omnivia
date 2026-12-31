//! Persistance SQLite. Seul module qui écrit des requêtes (ARC-07).

mod artwork;
mod collections;
mod index;
mod library;
mod music;
mod paths;
mod playlists;
mod viewing;

pub use collections::{AlbumHit, Entries, Entry};
pub use index::{Album, AlbumFile, AlbumFolder, Found, Known, Metadata, Pending, Problem, Summary};
pub use library::{
    Annotation, Dates, Decision, Detail, DuplicateGroup, FileRecord, Folder, Item, Location, Page,
};
pub use music::Song;
pub use playlists::{Playlist, PlaylistItem};
pub use viewing::{Order, Slide};

use std::path::{Path, PathBuf};

use omnivia_core::exclusion::{self, ExclusionKind};
use omnivia_core::location::{overlap, path_key, Overlap};
use omnivia_core::matcher::{folder_note, Matcher, Note};
use omnivia_core::settings::Settings;
use rusqlite::{params, Connection, OptionalExtension};
use rusqlite_migration::{Migrations, SchemaVersion, M};
use serde::Serialize;

const SCHEMA: &[M<'static>] = &[
    M::up(include_str!("schema_v1.sql")),
    M::up(include_str!("schema_v2.sql")),
    M::up(include_str!("schema_v3.sql")),
    M::up(include_str!("schema_v4.sql")),
    M::up(include_str!("schema_v5.sql")),
    M::up(include_str!("schema_v6.sql")),
];
const SETTINGS_KEY: &str = "app";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("base de données : {0}")]
    Database(#[from] rusqlite::Error),
    #[error("migration : {0}")]
    Migration(#[from] rusqlite_migration::Error),
    #[error("la base de données est endommagée")]
    Corrupted,
    #[error("la base vient d’une version plus récente d’Omnivia")]
    TooNew,
    #[error("ce dossier est déjà un emplacement")]
    RootExists,
    #[error("ce dossier est à l’intérieur d’un emplacement existant")]
    RootInside,
    #[error("ce dossier contient un emplacement existant")]
    RootContains,
    #[error("un dossier Windows se désactive mais ne se retire pas")]
    KnownRoot,
    #[error("élément introuvable")]
    NotFound,
    #[error("saisie invalide")]
    Invalid,
    #[error("cette exclusion existe déjà")]
    ExclusionExists,
    #[error("une playlist porte déjà ce nom")]
    PlaylistExists,
    #[error("le contenu de ce fichier n’a pas encore été lu")]
    NotAnalyzed,
}

impl Error {
    /// Code stable, traduit par l’interface (LOC-03, REL-15).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Database(_) | Self::Migration(_) => "database",
            Self::Corrupted => "corrupted",
            Self::TooNew => "too_new",
            Self::RootExists => "root_exists",
            Self::RootInside => "root_inside",
            Self::RootContains => "root_contains",
            Self::KnownRoot => "known_root",
            Self::NotFound => "not_found",
            Self::Invalid => "invalid",
            Self::ExclusionExists => "exclusion_exists",
            Self::PlaylistExists => "playlist_exists",
            Self::NotAnalyzed => "not_analyzed",
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Pictures,
    Videos,
    Music,
    Custom,
}

impl Origin {
    fn as_str(self) -> &'static str {
        match self {
            Self::Pictures => "pictures",
            Self::Videos => "videos",
            Self::Music => "music",
            Self::Custom => "custom",
        }
    }

    fn parse(value: &str) -> Self {
        match value {
            "pictures" => Self::Pictures,
            "videos" => Self::Videos,
            "music" => Self::Music,
            _ => Self::Custom,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Root {
    pub id: i64,
    pub origin: Origin,
    pub display: String,
    pub enabled: bool,
    /// Faux si le dossier est absent (disque débranché). Rien n’est alors supprimé.
    pub available: bool,
    /// Vrai si une exclusion couvre tout l’emplacement.
    pub excluded: bool,
}

#[derive(Debug, Serialize)]
pub struct Exclusion {
    pub id: i64,
    pub kind: ExclusionKind,
    pub value: String,
    /// Conflit avec une autre règle, pour les dossiers seulement.
    pub note: Option<Note>,
}

pub struct Store(Connection);

impl Store {
    /// Ouvre ou crée la base, après contrôle d’intégrité et sauvegarde avant migration.
    pub fn open(file: &Path) -> Result<Self> {
        let mut db = Connection::open(file)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        let check: String = db
            .query_row("PRAGMA quick_check", [], |row| row.get(0))
            .map_err(|_| Error::Corrupted)?;
        if check != "ok" {
            return Err(Error::Corrupted);
        }
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "foreign_keys", true)?;
        // Suffisant avec WAL : au pire, le dernier lot est refait après une coupure.
        db.pragma_update(None, "synchronous", "NORMAL")?;
        migrate(&mut db, file, SCHEMA)?;
        let store = Self(db);
        store.fill_filename_dates()?;
        Ok(store)
    }

    /// Connexion supplémentaire à une base déjà ouverte et contrôlée par [`open`].
    ///
    /// [`open`]: Store::open
    pub fn connect(file: &Path) -> Result<Self> {
        let db = Connection::open(file)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.pragma_update(None, "foreign_keys", true)?;
        db.pragma_update(None, "synchronous", "NORMAL")?;
        Ok(Self(db))
    }

    pub fn settings(&self) -> Result<Settings> {
        let stored: Option<String> = self
            .0
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                [SETTINGS_KEY],
                |row| row.get(0),
            )
            .optional()?;
        Ok(stored
            .and_then(|json| serde_json::from_str::<Settings>(&json).ok())
            .unwrap_or_default())
    }

    pub fn save_settings(&self, settings: Settings) -> Result<()> {
        let json = serde_json::to_string(&settings).map_err(|_| Error::Invalid)?;
        self.0.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![SETTINGS_KEY, json],
        )?;
        Ok(())
    }

    /// Enregistre un dossier connu de Windows, ou suit son déplacement.
    pub fn ensure_known_root(&self, origin: Origin, path: &Path) -> Result<()> {
        if origin == Origin::Custom {
            return Err(Error::Invalid);
        }
        let display = path.to_string_lossy();
        // `OR IGNORE` : deux dossiers Windows redirigés au même endroit n’en font qu’un.
        self.0.execute(
            "UPDATE OR IGNORE roots SET path = ?2, path_key = ?3, display = ?4 WHERE origin = ?1",
            params![
                origin.as_str(),
                paths::encode(path),
                path_key(&display, cfg!(windows)),
                display
            ],
        )?;
        self.0.execute(
            "INSERT OR IGNORE INTO roots (origin, path, path_key, display) VALUES (?1, ?2, ?3, ?4)",
            params![
                origin.as_str(),
                paths::encode(path),
                path_key(&display, cfg!(windows)),
                display
            ],
        )?;
        Ok(())
    }

    /// Ajoute un dossier choisi par l’utilisateur, sans recouvrement avec les autres.
    pub fn add_custom_root(&self, path: &Path) -> Result<()> {
        if !path.is_absolute() || !path.is_dir() {
            return Err(Error::Invalid);
        }
        let display = path.to_string_lossy();
        let key = path_key(&display, cfg!(windows));
        let mut statement = self.0.prepare("SELECT path_key FROM roots")?;
        for existing in statement.query_map([], |row| row.get::<_, String>(0))? {
            match overlap(&key, &existing?) {
                Some(Overlap::Same) => return Err(Error::RootExists),
                Some(Overlap::Inside) => return Err(Error::RootInside),
                Some(Overlap::Contains) => return Err(Error::RootContains),
                None => {}
            }
        }
        self.0.execute(
            "INSERT INTO roots (origin, path, path_key, display) VALUES ('custom', ?1, ?2, ?3)",
            params![paths::encode(path), key, display],
        )?;
        Ok(())
    }

    pub fn roots(&self) -> Result<Vec<Root>> {
        let matcher = self.matcher()?;
        let mut statement = self.0.prepare(
            "SELECT id, origin, path, display, enabled FROM roots
             ORDER BY origin = 'custom', id",
        )?;
        let rows = statement.query_map([], |row| {
            let path: PathBuf = paths::decode(&row.get::<_, Vec<u8>>(2)?);
            Ok(Root {
                id: row.get(0)?,
                origin: Origin::parse(&row.get::<_, String>(1)?),
                display: row.get(3)?,
                enabled: row.get(4)?,
                available: path.is_dir(),
                excluded: matcher.excludes_path(&path.to_string_lossy()),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_root_enabled(&self, id: i64, enabled: bool) -> Result<()> {
        let changed = self.0.execute(
            "UPDATE roots SET enabled = ?2 WHERE id = ?1",
            params![id, enabled],
        )?;
        if changed == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    /// Retire un emplacement de l’index. Aucun fichier du disque n’est touché.
    pub fn remove_root(&self, id: i64) -> Result<()> {
        let origin: Option<String> = self
            .0
            .query_row("SELECT origin FROM roots WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()?;
        match origin.as_deref() {
            None => Err(Error::NotFound),
            Some("custom") => {
                self.0.execute("DELETE FROM roots WHERE id = ?1", [id])?;
                Ok(())
            }
            Some(_) => Err(Error::KnownRoot),
        }
    }

    pub fn exclusions(&self) -> Result<Vec<Exclusion>> {
        let mut statement = self
            .0
            .prepare("SELECT id, kind, value FROM exclusions ORDER BY kind, value")?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        let mut list = Vec::new();
        for row in rows {
            let (id, kind, value) = row?;
            if let Some(kind) = ExclusionKind::parse(&kind) {
                list.push(Exclusion {
                    id,
                    kind,
                    value,
                    note: None,
                });
            }
        }
        let key = |path: &str| path_key(path, cfg!(windows));
        let folders: Vec<String> = list
            .iter()
            .filter(|e| e.kind == ExclusionKind::Folder)
            .map(|e| key(&e.value))
            .collect();
        let roots: Vec<String> = {
            let mut statement = self.0.prepare("SELECT path_key FROM roots")?;
            let rows = statement.query_map([], |row| row.get(0))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        for exclusion in &mut list {
            if exclusion.kind == ExclusionKind::Folder {
                exclusion.note = folder_note(&key(&exclusion.value), &folders, &roots);
            }
        }
        Ok(list)
    }

    /// Ajoute un motif de nom ou une extension saisis par l’utilisateur.
    pub fn add_pattern_exclusion(&self, kind: ExclusionKind, value: &str) -> Result<()> {
        let value = exclusion::normalize(kind, value).ok_or(Error::Invalid)?;
        self.insert_exclusion(kind, &value)
    }

    pub fn add_folder_exclusion(&self, path: &Path) -> Result<()> {
        if !path.is_absolute() {
            return Err(Error::Invalid);
        }
        let value = path.to_string_lossy();
        let key = path_key(&value, cfg!(windows));
        let same = self
            .exclusions()?
            .iter()
            .any(|e| e.kind == ExclusionKind::Folder && path_key(&e.value, cfg!(windows)) == key);
        if same {
            return Err(Error::ExclusionExists);
        }
        self.insert_exclusion(ExclusionKind::Folder, &value)
    }

    /// Les exclusions prêtes à être appliquées.
    pub fn matcher(&self) -> Result<Matcher> {
        let rules = self.exclusions()?;
        Ok(Matcher::new(
            rules.iter().map(|e| (e.kind, e.value.as_str())),
            cfg!(windows),
        ))
    }

    fn insert_exclusion(&self, kind: ExclusionKind, value: &str) -> Result<()> {
        let added = self.0.execute(
            "INSERT OR IGNORE INTO exclusions (kind, value) VALUES (?1, ?2)",
            params![kind.as_str(), value],
        )?;
        if added == 0 {
            return Err(Error::ExclusionExists);
        }
        Ok(())
    }

    pub fn remove_exclusion(&self, id: i64) -> Result<()> {
        if self
            .0
            .execute("DELETE FROM exclusions WHERE id = ?1", [id])?
            == 0
        {
            return Err(Error::NotFound);
        }
        Ok(())
    }
}

/// Migre le schéma. Une base existante est copiée avant d’être modifiée (REL-02, REL-08).
fn migrate(db: &mut Connection, file: &Path, schema: &[M<'static>]) -> Result<()> {
    let migrations = Migrations::from_slice(schema);
    match migrations.current_version(db)? {
        SchemaVersion::Outside(_) => return Err(Error::TooNew),
        SchemaVersion::Inside(version) if version.get() < schema.len() => {
            let mut backup = file.as_os_str().to_owned();
            backup.push(format!(".v{}.bak", version.get()));
            db.backup(
                rusqlite::MAIN_DB,
                PathBuf::from(backup),
                None::<fn(rusqlite::backup::Progress)>,
            )?;
        }
        _ => {}
    }
    migrations.to_latest(db)?;
    Ok(())
}

#[cfg(test)]
mod migration_tests {
    use super::*;

    #[test]
    fn sauvegarde_avant_migration_et_donnees_conservees() {
        let dir = std::env::temp_dir().join(format!("omnivia-mig-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dossier de test");
        let file = dir.join("base.sqlite");
        let v1 = [M::up("CREATE TABLE t (x)")];
        let v2 = [
            M::up("CREATE TABLE t (x)"),
            M::up("ALTER TABLE t ADD COLUMN y"),
        ];
        let mut db = Connection::open(&file).expect("base");
        migrate(&mut db, &file, &v1).expect("v1");
        db.execute("INSERT INTO t (x) VALUES (7)", [])
            .expect("ligne");
        migrate(&mut db, &file, &v2).expect("v2");
        let x: i64 = db
            .query_row("SELECT x FROM t", [], |r| r.get(0))
            .expect("lecture");
        assert_eq!(x, 7);
        assert!(dir.join("base.sqlite.v1.bak").is_file());
        // Une base plus récente que le programme est refusée.
        assert!(matches!(migrate(&mut db, &file, &v1), Err(Error::TooNew)));
        drop(db);
        std::fs::remove_dir_all(dir).expect("nettoyage");
    }

    #[test]
    fn base_de_l_etape_precedente_reprise_sans_perte() {
        let dir = std::env::temp_dir().join(format!("omnivia-v1-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dossier de test");
        let file = dir.join("omnivia.sqlite");
        let mut db = Connection::open(&file).expect("base");
        migrate(&mut db, &file, &SCHEMA[..1]).expect("v1");
        db.execute_batch("INSERT INTO exclusions (kind, value) VALUES ('extension', 'tmp')")
            .expect("donnée");
        drop(db);
        let store = Store::open(&file).expect("migration vers la version courante");
        assert_eq!(store.exclusions().expect("exclusions")[0].value, "tmp");
        assert_eq!(store.summary().expect("résumé"), Summary::default());
        assert!(dir.join("omnivia.sqlite.v1.bak").is_file());
        drop(store);
        std::fs::remove_dir_all(dir).expect("nettoyage");
    }
}
