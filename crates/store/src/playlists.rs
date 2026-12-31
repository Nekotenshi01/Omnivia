//! Playlists : créer, renommer, supprimer, ajouter, retirer et ordonner des pistes.

use omnivia_core::queue::{Repeat, Shuffle};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;

use crate::index::{FILES_WITH_ROOT, VISIBLE};
use crate::{Error, Result, Store};

const MAX_NAME: usize = 100;

#[derive(Debug, Serialize)]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    pub count: i64,
    pub shuffle: Shuffle,
    pub repeat: Repeat,
    /// Moment où la pochette a été choisie ; absent sans pochette.
    pub cover: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct PlaylistItem {
    /// Identifiant de la ligne : une piste peut figurer deux fois.
    pub id: i64,
    /// `None` : le fichier n'est plus disponible.
    pub file: Option<i64>,
    pub name: String,
}

fn valid(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME || name.chars().any(char::is_control) {
        return Err(Error::Invalid);
    }
    Ok(name)
}

fn taken(error: rusqlite::Error) -> Error {
    match error.sqlite_error_code() {
        Some(rusqlite::ErrorCode::ConstraintViolation) => Error::PlaylistExists,
        _ => error.into(),
    }
}

fn repeat_text(repeat: Repeat) -> &'static str {
    match repeat {
        Repeat::Off => "off",
        Repeat::All => "all",
        Repeat::One => "one",
    }
}

fn found(changed: usize) -> Result<()> {
    if changed == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

impl Store {
    pub fn playlists(&self) -> Result<Vec<Playlist>> {
        let mut statement = self.0.prepare(
            "SELECT p.id, p.name, COUNT(i.id), p.shuffle, p.repeat, p.cover_changed
             FROM playlists p
             LEFT JOIN playlist_items i ON i.playlist = p.id
             GROUP BY p.id ORDER BY p.name COLLATE NOCASE",
        )?;
        let rows = statement.query_map([], |r| {
            Ok(Playlist {
                id: r.get(0)?,
                name: r.get(1)?,
                count: r.get(2)?,
                shuffle: match r.get::<_, i64>(3)? {
                    1 => Shuffle::Random,
                    2 => Shuffle::Least,
                    3 => Shuffle::Favorites,
                    _ => Shuffle::Off,
                },
                repeat: match r.get::<_, String>(4)?.as_str() {
                    "all" => Repeat::All,
                    "one" => Repeat::One,
                    _ => Repeat::Off,
                },
                cover: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn create_playlist(&self, name: &str) -> Result<i64> {
        self.0
            .execute("INSERT INTO playlists (name) VALUES (?1)", [valid(name)?])
            .map_err(taken)?;
        Ok(self.0.last_insert_rowid())
    }

    pub fn rename_playlist(&self, id: i64, name: &str) -> Result<()> {
        found(
            self.0
                .execute(
                    "UPDATE playlists SET name = ?2 WHERE id = ?1",
                    params![id, valid(name)?],
                )
                .map_err(taken)?,
        )
    }

    pub fn delete_playlist(&self, id: i64) -> Result<()> {
        found(
            self.0
                .execute("DELETE FROM playlists WHERE id = ?1", [id])?,
        )
    }

    pub fn set_playlist_modes(&self, id: i64, shuffle: Shuffle, repeat: Repeat) -> Result<()> {
        found(self.0.execute(
            "UPDATE playlists SET shuffle = ?2, repeat = ?3 WHERE id = ?1",
            params![id, shuffle as i64, repeat_text(repeat)],
        )?)
    }

    /// Ajoute des pistes audio à la fin.
    pub fn add_to_playlist(&self, playlist: i64, files: &[i64]) -> Result<()> {
        let transaction = self.0.unchecked_transaction()?;
        let mut position: i64 = transaction.query_row(
            "SELECT COALESCE(MAX(position), 0) FROM playlist_items WHERE playlist = ?1",
            [playlist],
            |r| r.get(0),
        )?;
        for &file in files {
            let record = self.file(file)?;
            if record.media != omnivia_core::media::Media::Audio {
                return Err(Error::Invalid);
            }
            let hash = record.hash.ok_or(Error::NotAnalyzed)?;
            position += 1;
            transaction
                .execute(
                    "INSERT INTO playlist_items (playlist, position, hash, file, name)
                     SELECT ?1, ?2, ?3, f.id, f.display_name FROM files f WHERE f.id = ?4",
                    params![playlist, position, hash, file],
                )
                .map_err(|_| Error::NotFound)?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn remove_from_playlist(&self, item: i64) -> Result<()> {
        found(
            self.0
                .execute("DELETE FROM playlist_items WHERE id = ?1", [item])?,
        )
    }

    /// Échange la piste avec sa voisine ; sans effet au bout de la liste.
    pub fn move_in_playlist(&self, item: i64, down: bool) -> Result<()> {
        let (playlist, position): (i64, i64) = self
            .0
            .query_row(
                "SELECT playlist, position FROM playlist_items WHERE id = ?1",
                [item],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or(Error::NotFound)?;
        let (compare, direction) = if down { (">", "ASC") } else { ("<", "DESC") };
        let neighbour: Option<(i64, i64)> = self
            .0
            .query_row(
                &format!(
                    "SELECT id, position FROM playlist_items
                     WHERE playlist = ?1 AND position {compare} ?2
                     ORDER BY position {direction} LIMIT 1"
                ),
                [playlist, position],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((other, place)) = neighbour {
            let transaction = self.0.unchecked_transaction()?;
            let update = "UPDATE playlist_items SET position = ?2 WHERE id = ?1";
            transaction.execute(update, [item, place])?;
            transaction.execute(update, [other, position])?;
            transaction.commit()?;
        }
        Ok(())
    }

    /// Les pistes dans l'ordre, avec le fichier qui les lit aujourd'hui.
    pub fn playlist_items(&self, playlist: i64) -> Result<Vec<PlaylistItem>> {
        let available = format!(
            "SELECT f.id FROM {FILES_WITH_ROOT} LEFT JOIN contents c ON c.id = f.content_id
             WHERE {VISIBLE} AND f.media = 'audio'"
        );
        let mut statement = self.0.prepare(&format!(
            "SELECT i.id, COALESCE(
                 ({available} AND f.id = i.file AND c.hash = i.hash),
                 ({available} AND c.hash = i.hash ORDER BY f.id LIMIT 1),
                 ({available} AND f.id = i.file AND f.display_name = i.name)
             ), i.name
             FROM playlist_items i WHERE i.playlist = ?1 ORDER BY i.position"
        ))?;
        let rows = statement.query_map([playlist], |r| {
            Ok(PlaylistItem {
                id: r.get(0)?,
                file: r.get(1)?,
                name: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
