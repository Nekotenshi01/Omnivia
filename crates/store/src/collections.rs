//! Recherche, favoris et fichiers récents. Chaque contenu n’apparaît qu’une fois ;
//! marquer ou ouvrir une copie vaut pour le contenu.

use std::collections::HashSet;

use omnivia_core::media::Media;
use omnivia_core::text::sort_key;
use rusqlite::params;
use serde::Serialize;

use crate::index::{FILES_WITH_ROOT, VISIBLE};
use crate::library::{date_columns, NAME_DATE};
use crate::{Result, Store};

/// Fichiers récents conservés.
const RECENTS: i64 = 200;

const MONTHS: [&str; 12] = [
    "janvier january",
    "fevrier february",
    "mars march",
    "avril april",
    "mai may",
    "juin june",
    "juillet july",
    "aout august",
    "septembre september",
    "octobre october",
    "novembre november",
    "decembre december",
];

#[derive(Debug, Serialize)]
pub struct Entry {
    pub id: i64,
    pub name: String,
    pub media: Media,
    pub date: String,
    pub title: Option<String>,
    /// Nom du dossier qui contient le fichier.
    pub album: String,
    pub modified: i64,
    pub favorite: bool,
    /// Jours écoulés depuis l’ouverture, pour les fichiers récents.
    pub days: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct AlbumHit {
    pub id: i64,
    pub name: String,
    pub count: i64,
}

#[derive(Debug, Default, Serialize)]
pub struct Entries {
    pub items: Vec<Entry>,
    pub total: usize,
    pub albums: Vec<AlbumHit>,
}

/// Une ligne lue, son contenu et le texte où chercher.
struct Row {
    entry: Entry,
    content: i64,
    text: String,
}

/// Sans casse ni accents, même écrits en deux caractères.
fn fold(text: &str) -> String {
    sort_key(text)
        .chars()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .collect::<String>()
        .replace('’', "'")
        .replace('œ', "oe")
        .replace('æ', "ae")
}

/// « 2026-08-14 … » se cherche aussi par « 14/08/2026 » et « août 2026 ».
fn date_text(date: &str) -> String {
    let mut parts = date.get(..10).unwrap_or(date).split('-');
    let (year, month, day) = (parts.next(), parts.next(), parts.next());
    match (year, month, day) {
        (Some(year), Some(month), Some(day)) => {
            let name = month
                .parse::<usize>()
                .ok()
                .and_then(|m| MONTHS.get(m.wrapping_sub(1)))
                .unwrap_or(&"");
            format!("{year}-{month}-{day} {day}/{month}/{year} {name}")
        }
        _ => date.into(),
    }
}

/// Dernier élément d’un chemin : la racine d’un emplacement porte le sien.
fn last_name(path: &str) -> &str {
    path.rsplit(['\\', '/'])
        .find(|part| !part.is_empty())
        .unwrap_or(path)
}

impl Store {
    fn rows(&self, media: Option<Media>, join: &str, days: &str, order: &str) -> Result<Vec<Row>> {
        let settings = self.settings()?;
        let (date, _) = date_columns(&settings, NAME_DATE);
        let favorites: HashSet<i64> = {
            let mut statement = self.0.prepare(
                "SELECT COALESCE(f.content_id, -f.id) FROM favorites v JOIN files f ON f.id = v.file_id",
            )?;
            let rows = statement.query_map([], |r| r.get(0))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let mut statement = self.0.prepare(&format!(
            "SELECT f.id, f.display_name, f.media, {date} AS date, f.modified_at / 1000000000,
                    COALESCE(f.content_id, -f.id), d.name,
                    COALESCE(a.title, json_extract(c.metadata, '$.title')), {days},
                    concat_ws(' ', json_extract(c.metadata, '$.title'), a.author,
                              json_extract(c.metadata, '$.artist'),
                              json_extract(c.metadata, '$.album'), a.description, a.comment)
             FROM {FILES_WITH_ROOT} {join}
             LEFT JOIN contents c ON c.id = f.content_id
             LEFT JOIN annotations a ON a.hash = c.hash
             WHERE {VISIBLE} AND (?1 IS NULL OR f.media = ?1)
             ORDER BY {order}, f.display_name COLLATE NOCASE, f.id"
        ))?;
        let rows = statement.query_map([media.map(Media::as_str)], |r| {
            let content = r.get(5)?;
            let entry = Entry {
                id: r.get(0)?,
                name: r.get(1)?,
                media: Media::parse(&r.get::<_, String>(2)?),
                date: r.get(3)?,
                modified: r.get(4)?,
                album: last_name(&r.get::<_, String>(6)?).into(),
                title: r.get(7)?,
                days: r.get(8)?,
                favorite: favorites.contains(&content),
            };
            Ok(Row {
                text: r.get(9)?,
                entry,
                content,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Une entrée par contenu, dans l’ordre reçu.
    fn entries(rows: impl IntoIterator<Item = Row>, limit: usize) -> Entries {
        let mut seen = HashSet::new();
        let mut items: Vec<Entry> = rows
            .into_iter()
            .filter(|row| seen.insert(row.content))
            .map(|row| row.entry)
            .collect();
        let total = items.len();
        items.truncate(limit);
        Entries {
            items,
            total,
            albums: Vec::new(),
        }
    }

    /// Fichiers et albums où se trouvent tous les mots demandés.
    pub fn search(&self, query: &str, media: Option<Media>, limit: usize) -> Result<Entries> {
        let query = fold(query);
        let words: Vec<&str> = query.split_whitespace().collect();
        if words.is_empty() {
            return Ok(Entries::default());
        }
        let found = |text: &str| words.iter().all(|word| text.contains(word));
        let rows = self.rows(media, "", "NULL", "date DESC")?;
        let mut result = Self::entries(
            rows.into_iter().filter(|row| {
                let e = &row.entry;
                let title = e.title.as_deref().unwrap_or("");
                found(&fold(&format!(
                    "{} {} {title} {} {}",
                    e.name,
                    e.album,
                    row.text,
                    date_text(&e.date)
                )))
            }),
            limit,
        );
        if media.is_none() {
            result.albums = self
                .folder_totals()?
                .into_iter()
                .filter(|(_, (parent, name, count))| {
                    let name = if parent.is_none() {
                        last_name(name)
                    } else {
                        name
                    };
                    *count > 0 && found(&fold(name))
                })
                .map(|(id, (_, name, count))| AlbumHit { id, name, count })
                .collect();
            result
                .albums
                .sort_by_cached_key(|album| (sort_key(&album.name), album.id));
            result.albums.truncate(50);
        }
        Ok(result)
    }

    /// Favoris, le dernier marqué d’abord.
    pub fn favorites(&self, media: Option<Media>, limit: usize) -> Result<Entries> {
        let rows = self.rows(
            media,
            "JOIN favorites v ON v.file_id = f.id",
            "NULL",
            "v.added_at DESC",
        )?;
        Ok(Self::entries(rows, limit))
    }

    pub fn is_favorite(&self, file: i64) -> Result<bool> {
        Ok(self.0.query_row(
            "SELECT EXISTS (SELECT 1 FROM favorites WHERE file_id = ?1 OR file_id IN
                 (SELECT id FROM files WHERE content_id =
                     (SELECT content_id FROM files WHERE id = ?1)))",
            [file],
            |r| r.get(0),
        )?)
    }

    /// Marque ce fichier, ou retire la marque de toutes les copies du contenu.
    pub fn set_favorite(&self, file: i64, on: bool) -> Result<()> {
        self.file(file)?;
        if on {
            self.0.execute(
                "INSERT OR IGNORE INTO favorites (file_id) VALUES (?1)",
                [file],
            )?;
        } else {
            self.0.execute(
                "DELETE FROM favorites WHERE file_id = ?1 OR file_id IN
                     (SELECT id FROM files WHERE content_id =
                         (SELECT content_id FROM files WHERE id = ?1))",
                [file],
            )?;
        }
        Ok(())
    }

    /// Fichiers ouverts, le dernier d’abord.
    pub fn recents(&self, media: Option<Media>) -> Result<Entries> {
        let rows = self.rows(
            media,
            "JOIN recents v ON v.file_id = f.id",
            "MAX(0, CAST(julianday(date('now', 'localtime'))
                 - julianday(date(v.opened_at, 'unixepoch', 'localtime')) AS INTEGER))",
            "v.opened_at DESC",
        )?;
        Ok(Self::entries(rows, usize::MAX))
    }

    pub fn mark_opened(&self, file: i64) -> Result<()> {
        self.file(file)?;
        self.0.execute(
            "INSERT OR REPLACE INTO recents (file_id) VALUES (?1)",
            [file],
        )?;
        self.0.execute(
            "DELETE FROM recents WHERE file_id NOT IN
                 (SELECT file_id FROM recents ORDER BY opened_at DESC LIMIT ?1)",
            params![RECENTS],
        )?;
        Ok(())
    }

    /// Oublie la liste ; aucun fichier n’est touché.
    pub fn clear_recents(&self) -> Result<()> {
        self.0.execute("DELETE FROM recents", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{date_text, fold, last_name};

    #[test]
    fn accents_casse_et_apostrophes_ne_comptent_pas() {
        assert_eq!(fold("Été À L’ŒUVRE"), "ete a l'oeuvre");
        // « é » écrit en deux caractères.
        assert_eq!(fold("Ete\u{301}"), "ete");
    }

    #[test]
    fn une_date_se_cherche_de_plusieurs_facons() {
        let text = date_text("2026-08-14 10:00:00");
        for part in ["2026-08-14", "14/08/2026", "08/2026", "aout", "august"] {
            assert!(text.contains(part), "{part}");
        }
        assert_eq!(date_text("1999"), "1999");
        assert!(date_text("2026-99-01").contains("2026"));
    }

    #[test]
    fn la_racine_d_un_emplacement_porte_un_nom_court() {
        assert_eq!(last_name(r"C:\Users\moi\Pictures\"), "Pictures");
        assert_eq!(last_name("/home/moi/Images"), "Images");
        assert_eq!(last_name("Vacances"), "Vacances");
    }
}
