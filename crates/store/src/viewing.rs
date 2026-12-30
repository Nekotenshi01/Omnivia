//! Diaporama, reprise de lecture et entretien du cache des miniatures.

use std::collections::{HashMap, HashSet};

use omnivia_core::text::sort_key;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::index::{FILES_WITH_ROOT, VISIBLE};
use crate::{Error, Result, Store};

/// En deçà ou à moins de cette marge de la fin, rien n’est à reprendre.
const MARGIN_MS: i64 = 5_000;

#[derive(Debug, Serialize)]
pub struct Slide {
    pub id: i64,
    pub name: String,
    /// Secondes : sert à renouveler l’image affichée.
    pub modified: i64,
    pub date: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Order {
    /// Par sous-dossier puis par nom, les nombres dans l’ordre des nombres.
    Name,
    Date,
}

/// Clé où « 2 » vient avant « 10 ».
fn natural_key(text: &str) -> Vec<(u64, String)> {
    let mut parts = Vec::new();
    let mut chars = sort_key(text)
        .chars()
        .collect::<Vec<_>>()
        .into_iter()
        .peekable();
    while chars.peek().is_some() {
        let mut word = String::new();
        while let Some(c) = chars.next_if(|c| !c.is_ascii_digit()) {
            word.push(c);
        }
        let mut number: u64 = 0;
        while let Some(digit) = chars.next_if(char::is_ascii_digit) {
            number = number
                .saturating_mul(10)
                .saturating_add(u64::from(digit) - u64::from('0'));
        }
        // Le texte d’abord, puis le nombre qui le suit.
        parts.push((0, word));
        parts.push((number, String::new()));
    }
    parts
}

impl Store {
    /// Les images d’un album, avec ou sans celles de ses sous-albums.
    pub fn slides(&self, folder: i64, recursive: bool, order: Order) -> Result<Vec<Slide>> {
        // Chemin de noms de chaque dossier sous l’album demandé.
        let mut paths: HashMap<i64, Vec<Vec<(u64, String)>>> =
            HashMap::from([(folder, Vec::new())]);
        if recursive {
            let mut statement = self
                .0
                .prepare("SELECT id, name FROM folders WHERE parent_id = ?1")?;
            let mut pending = vec![folder];
            while let Some(parent) = pending.pop() {
                let children = statement
                    .query_map([parent], |r| {
                        Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                for (id, name) in children {
                    let mut path = paths.get(&parent).cloned().unwrap_or_default();
                    path.push(natural_key(&name));
                    paths.insert(id, path);
                    pending.push(id);
                }
            }
        }
        let settings = self.settings()?;
        let (date, _) = crate::library::date_columns(&settings, crate::library::NAME_DATE);
        let mut statement = self.0.prepare(&format!(
            "SELECT f.id, f.display_name, f.modified_at / 1000000000, {date}
             FROM {FILES_WITH_ROOT} LEFT JOIN contents c ON c.id = f.content_id
             LEFT JOIN annotations a ON a.hash = c.hash
             WHERE f.folder_id = ?1 AND f.media = 'image' AND {VISIBLE}"
        ))?;
        let mut slides = Vec::new();
        for (id, path) in &paths {
            let rows = statement.query_map([id], |r| {
                Ok(Slide {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    modified: r.get(2)?,
                    date: r.get(3)?,
                })
            })?;
            for slide in rows {
                slides.push((path, slide?));
            }
        }
        slides.sort_by_cached_key(|(path, s)| {
            let date = (order == Order::Date).then(|| s.date.clone());
            (date, (*path).clone(), natural_key(&s.name), s.id)
        });
        Ok(slides.into_iter().map(|(_, s)| s).collect())
    }

    /// Position où reprendre la vidéo, en millisecondes.
    pub fn position(&self, file: i64) -> Result<i64> {
        let Some(hash) = self.file(file)?.hash else {
            return Ok(0);
        };
        Ok(self
            .0
            .query_row(
                "SELECT position_ms FROM playback WHERE hash = ?1",
                [hash],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0))
    }

    /// Mémorise la position ; au tout début ou à la fin, elle est oubliée.
    pub fn set_position(&self, file: i64, position_ms: i64, duration_ms: i64) -> Result<()> {
        if position_ms < 0 {
            return Err(Error::Invalid);
        }
        let Some(hash) = self.file(file)?.hash else {
            return Ok(());
        };
        if position_ms < MARGIN_MS || position_ms > duration_ms - MARGIN_MS {
            self.0
                .execute("DELETE FROM playback WHERE hash = ?1", [hash])?;
        } else {
            self.0.execute(
                "INSERT OR REPLACE INTO playback (hash, position_ms) VALUES (?1, ?2)",
                params![hash, position_ms],
            )?;
        }
        Ok(())
    }

    /// Empreintes encore connues : les miniatures des autres peuvent être effacées.
    pub fn known_hashes(&self) -> Result<HashSet<Vec<u8>>> {
        let mut statement = self.0.prepare("SELECT hash FROM contents")?;
        let rows = statement.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
