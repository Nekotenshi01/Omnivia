//! Ce que le lecteur musical lit dans la base.

use std::path::PathBuf;

use omnivia_core::media::Media;
use omnivia_core::text::sort_key;
use rusqlite::OptionalExtension;
use serde::Serialize;

use crate::index::{FILES_WITH_ROOT, VISIBLE};
use crate::{Result, Store};

const PREFS_KEY: &str = "player";

#[derive(Debug, Clone, Serialize)]
pub struct Song {
    pub id: i64,
    #[serde(skip)]
    pub path: PathBuf,
    /// Secondes.
    pub modified: i64,
    pub title: String,
    pub artist: String,
    pub album: String,
    #[serde(skip)]
    pub number: i64,
    pub duration_ms: i64,
}

impl Store {
    /// Une piste audio visible ; la saisie d’Omnivia passe avant l’étiquette du fichier.
    pub fn song(&self, id: i64) -> Result<Option<Song>> {
        let Ok(record) = self.file(id) else {
            return Ok(None);
        };
        if record.media != Media::Audio || record.state == "online" {
            return Ok(None);
        }
        let song = self
            .0
            .query_row(
                "SELECT f.display_name, COALESCE(a.title, json_extract(c.metadata, '$.title')),
                        COALESCE(a.author, json_extract(c.metadata, '$.artist')),
                        json_extract(c.metadata, '$.album'), json_extract(c.metadata, '$.track'),
                        c.duration_ms
                 FROM files f LEFT JOIN contents c ON c.id = f.content_id
                 LEFT JOIN annotations a ON a.hash = c.hash WHERE f.id = ?1",
                [id],
                |r| {
                    let name: String = r.get(0)?;
                    let stem = name.rsplit_once('.').map_or(name.as_str(), |(s, _)| s);
                    Ok(Song {
                        id,
                        path: record.path.clone(),
                        modified: record.modified_at / 1_000_000_000,
                        title: r
                            .get::<_, Option<String>>(1)?
                            .unwrap_or_else(|| stem.into()),
                        artist: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                        album: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                        number: r.get::<_, Option<i64>>(4)?.unwrap_or(0),
                        duration_ms: r.get::<_, Option<i64>>(5)?.unwrap_or(0),
                    })
                },
            )
            .optional()?;
        Ok(song)
    }

    /// Toutes les pistes, une fois par contenu, par artiste, album puis numéro.
    pub fn songs(&self) -> Result<Vec<Song>> {
        let mut statement = self.0.prepare(&format!(
            "SELECT MIN(f.id) FROM {FILES_WITH_ROOT}
             WHERE {VISIBLE} AND f.media = 'audio' GROUP BY COALESCE(f.content_id, -f.id)"
        ))?;
        let ids = statement
            .query_map([], |r| r.get::<_, i64>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut songs = Vec::with_capacity(ids.len());
        for id in ids {
            songs.extend(self.song(id)?);
        }
        songs.sort_by_cached_key(|s| {
            (
                sort_key(&s.artist),
                sort_key(&s.album),
                s.number,
                sort_key(&s.title),
                s.id,
            )
        });
        Ok(songs)
    }

    /// Image qui représente un dossier : la couverture choisie, sinon la première image.
    pub fn folder_image(&self, folder: i64) -> Result<Option<i64>> {
        Ok(self
            .0
            .query_row(
                "SELECT COALESCE(
                     (SELECT file_id FROM folder_covers WHERE folder_id = ?1),
                     (SELECT id FROM files WHERE folder_id = ?1 AND media = 'image'
                      AND state = 'present' ORDER BY display_name COLLATE NOCASE LIMIT 1))",
                [folder],
                |r| r.get(0),
            )
            .optional()?
            .flatten())
    }

    /// Préférences du lecteur, en JSON.
    pub fn player_prefs(&self) -> Result<Option<String>> {
        Ok(self
            .0
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                [PREFS_KEY],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn set_player_prefs(&self, json: &str) -> Result<()> {
        self.0.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
            [PREFS_KEY, json],
        )?;
        Ok(())
    }
}
