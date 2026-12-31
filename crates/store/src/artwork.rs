//! Pochettes choisies par l’utilisateur, écoutes comptées et fichiers retirés
//! d’Omnivia. Aucun fichier du disque n’est modifié.

use std::collections::HashMap;

use omnivia_core::exclusion::ExclusionKind;
use omnivia_core::queue::Fact;
use rusqlite::{params, OptionalExtension};

use crate::{Error, Result, Store};

const NOW: &str = "CAST(unixepoch('subsec') * 1000 AS INTEGER)";

impl Store {
    /// Pochette (JPEG) d’une musique ou d’une vidéo ; `None` la retire.
    pub fn set_artwork(&self, file: i64, image: Option<&[u8]>) -> Result<()> {
        let hash = self.file(file)?.hash.ok_or(Error::NotAnalyzed)?;
        match image {
            Some(image) => self.0.execute(
                &format!(
                    "INSERT OR REPLACE INTO artworks (hash, image, changed) VALUES (?1, ?2, {NOW})"
                ),
                params![hash, image],
            )?,
            None => self
                .0
                .execute("DELETE FROM artworks WHERE hash = ?1", [hash])?,
        };
        Ok(())
    }

    pub fn artwork(&self, hash: &[u8]) -> Result<Option<Vec<u8>>> {
        Ok(self
            .0
            .prepare_cached("SELECT image FROM artworks WHERE hash = ?1")?
            .query_row([hash], |r| r.get(0))
            .optional()?)
    }

    /// Fichiers qui ont une pochette choisie, avec le moment du choix.
    pub fn artworks(&self) -> Result<HashMap<i64, i64>> {
        let mut statement = self.0.prepare(
            "SELECT f.id, a.changed FROM artworks a JOIN contents c ON c.hash = a.hash
             JOIN files f ON f.content_id = c.id",
        )?;
        let rows = statement.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_playlist_cover(&self, playlist: i64, image: Option<&[u8]>) -> Result<()> {
        let changed = self.0.execute(
            &format!(
                "UPDATE playlists SET cover = ?2,
                 cover_changed = CASE WHEN ?2 IS NULL THEN NULL ELSE {NOW} END WHERE id = ?1"
            ),
            params![playlist, image],
        )?;
        if changed == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    pub fn playlist_cover(&self, playlist: i64) -> Result<Option<Vec<u8>>> {
        Ok(self
            .0
            .query_row(
                "SELECT cover FROM playlists WHERE id = ?1",
                [playlist],
                |r| r.get(0),
            )
            .optional()?
            .flatten())
    }

    /// Une écoute de plus pour ce contenu.
    pub fn mark_played(&self, file: i64) -> Result<()> {
        if let Some(hash) = self.file(file)?.hash {
            self.0.execute(
                "INSERT INTO plays (hash, count) VALUES (?1, 1)
                 ON CONFLICT (hash) DO UPDATE SET count = count + 1",
                [hash],
            )?;
        }
        Ok(())
    }

    /// Écoutes et favoris de ces fichiers, dans le même ordre.
    pub fn facts(&self, files: &[i64]) -> Result<Vec<Fact>> {
        let mut statement = self.0.prepare(
            "SELECT COALESCE((SELECT p.count FROM plays p JOIN contents c ON c.hash = p.hash
                              WHERE c.id = f.content_id), 0) FROM files f WHERE f.id = ?1",
        )?;
        files
            .iter()
            .map(|&file| {
                Ok(Fact {
                    plays: statement
                        .query_row([file], |r| r.get(0))
                        .optional()?
                        .unwrap_or(0),
                    favorite: self.is_favorite(file)?,
                })
            })
            .collect()
    }

    /// Retire de la bibliothèque toutes les copies de ce contenu, sans toucher au
    /// disque : elles figurent parmi les exclusions, d’où on peut les remettre.
    pub fn hide(&self, file: i64) -> Result<()> {
        let paths: Vec<(i64, String)> = self
            .detail(file)?
            .locations
            .into_iter()
            .map(|l| (l.id, l.path))
            .collect();
        let transaction = self.0.unchecked_transaction()?;
        for (id, path) in paths {
            transaction.execute(
                "INSERT OR IGNORE INTO exclusions (kind, value) VALUES (?1, ?2)",
                params![ExclusionKind::File.as_str(), path],
            )?;
            transaction.execute("DELETE FROM files WHERE id = ?1", [id])?;
        }
        transaction.commit()?;
        Ok(())
    }
}
