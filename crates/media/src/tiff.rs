//! Modification d’un bloc EXIF (structure TIFF) sans rien déplacer : les valeurs
//! nouvelles et les tables modifiées sont ajoutées à la fin, et seuls les renvois
//! changent. Les positions internes (données des appareils, miniature) restent
//! donc valables.

use crate::{Error, Result};

pub const IMAGE_DESCRIPTION: u16 = 0x010E;
pub const DATE_TIME: u16 = 0x0132;
pub const ARTIST: u16 = 0x013B;
pub const DATE_TIME_ORIGINAL: u16 = 0x9003;
pub const USER_COMMENT: u16 = 0x9286;
const EXIF_POINTER: u16 = 0x8769;

const ASCII: u16 = 2;
const LONG: u16 = 4;
const UNDEFINED: u16 = 7;

/// Une étiquette à remplacer, ou à retirer si `value` est vide.
#[derive(Debug)]
pub struct Change {
    pub tag: u16,
    /// `true` : dans le sous-bloc Exif, sinon dans le bloc principal.
    pub exif: bool,
    pub value: Option<Vec<u8>>,
}

type Entry = [u8; 12];

struct Tiff {
    bytes: Vec<u8>,
    little: bool,
}

impl Tiff {
    fn u16(&self, b: &[u8]) -> u16 {
        let b = [b[0], b[1]];
        if self.little {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        }
    }

    fn u32(&self, b: &[u8]) -> u32 {
        let b = [b[0], b[1], b[2], b[3]];
        if self.little {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        }
    }

    fn put16(&self, value: u16) -> [u8; 2] {
        if self.little {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        }
    }

    fn put32(&self, value: u32) -> [u8; 4] {
        if self.little {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        }
    }

    /// Entrées d’une table et renvoi vers la suivante.
    fn table(&self, at: usize) -> Result<(Vec<Entry>, u32)> {
        let slice = |from: usize, size: usize| {
            self.bytes
                .get(from..from.saturating_add(size))
                .ok_or(Error::Unreadable)
        };
        let count = usize::from(self.u16(slice(at, 2)?));
        let entries = (0..count)
            .map(|i| {
                let mut entry = [0; 12];
                entry.copy_from_slice(slice(at + 2 + i * 12, 12)?);
                Ok(entry)
            })
            .collect::<Result<Vec<_>>>()?;
        // Certains appareils omettent le renvoi final.
        let next = slice(at + 2 + count * 12, 4).map_or(0, |b| self.u32(b));
        Ok((entries, next))
    }

    /// Ajoute à une position paire et renvoie celle-ci.
    fn append(&mut self, data: &[u8]) -> Result<u32> {
        if self.bytes.len() % 2 == 1 {
            self.bytes.push(0);
        }
        let at = u32::try_from(self.bytes.len()).map_err(|_| Error::Unreadable)?;
        self.bytes.extend_from_slice(data);
        Ok(at)
    }

    /// Efface une ancienne valeur rangée hors de la table, pour qu’un texte
    /// retiré ne reste pas lisible dans le fichier.
    fn erase(&mut self, entry: &Entry) {
        let unit = match self.u16(&entry[2..]) {
            1 | 2 | 6 | 7 => 1,
            3 | 8 => 2,
            4 | 9 | 11 => 4,
            5 | 10 | 12 => 8,
            _ => return,
        };
        let size = (self.u32(&entry[4..]) as usize).saturating_mul(unit);
        if size <= 4 {
            return;
        }
        let at = self.u32(&entry[8..]) as usize;
        if let Some(old) = self.bytes.get_mut(at..at.saturating_add(size)) {
            old.fill(0);
        }
    }

    fn entry(&mut self, tag: u16, kind: u16, count: usize, value: &[u8]) -> Result<Entry> {
        let mut entry = [0; 12];
        entry[..2].copy_from_slice(&self.put16(tag));
        entry[2..4].copy_from_slice(&self.put16(kind));
        entry[4..8]
            .copy_from_slice(&self.put32(u32::try_from(count).map_err(|_| Error::Unreadable)?));
        if value.len() <= 4 {
            entry[8..8 + value.len()].copy_from_slice(value);
        } else {
            let at = self.append(value)?;
            entry[8..].copy_from_slice(&self.put32(at));
        }
        Ok(entry)
    }

    fn apply(&mut self, entries: &mut Vec<Entry>, changes: &[&Change]) -> Result<()> {
        for change in changes {
            if let Some(at) = entries.iter().position(|e| self.u16(e) == change.tag) {
                let old = entries.remove(at);
                self.erase(&old);
            }
            let Some(value) = &change.value else { continue };
            let entry = if change.tag == USER_COMMENT {
                self.entry(change.tag, UNDEFINED, value.len(), value)?
            } else {
                let text = [value.as_slice(), &[0]].concat();
                self.entry(change.tag, ASCII, text.len(), &text)?
            };
            entries.push(entry);
        }
        entries.sort_by_key(|e| self.u16(e));
        Ok(())
    }

    fn write_table(&mut self, entries: &[Entry], next: u32) -> Result<u32> {
        let count = u16::try_from(entries.len()).map_err(|_| Error::Unreadable)?;
        let mut table = self.put16(count).to_vec();
        for entry in entries {
            table.extend_from_slice(entry);
        }
        table.extend(self.put32(next));
        self.append(&table)
    }
}

/// Bloc TIFF mis à jour ; `existing` absent : un bloc neuf est créé.
pub fn update(existing: Option<&[u8]>, changes: &[Change]) -> Result<Vec<u8>> {
    let bytes = existing.map_or_else(|| b"II*\0\x08\0\0\0\0\0\0\0\0\0".to_vec(), <[u8]>::to_vec);
    let little = match bytes.get(..4) {
        Some(b"II*\0") => true,
        Some(b"MM\0*") => false,
        _ => return Err(Error::Unreadable),
    };
    let mut tiff = Tiff { bytes, little };
    let first = tiff.bytes.get(4..8).ok_or(Error::Unreadable)?;
    let first = tiff.u32(first) as usize;
    let (mut main, next) = tiff.table(first)?;
    let (inner, outer): (Vec<&Change>, Vec<&Change>) = changes.iter().partition(|c| c.exif);
    if !inner.is_empty() {
        let pointer = main.iter().position(|e| tiff.u16(e) == EXIF_POINTER);
        let (mut entries, inner_next) = match pointer {
            Some(at) => tiff.table(tiff.u32(&main[at][8..]) as usize)?,
            None => (Vec::new(), 0),
        };
        tiff.apply(&mut entries, &inner)?;
        let at = tiff.write_table(&entries, inner_next)?;
        let value = tiff.put32(at);
        let entry = tiff.entry(EXIF_POINTER, LONG, 1, &value)?;
        match pointer {
            Some(index) => main[index] = entry,
            None => main.push(entry),
        }
    }
    tiff.apply(&mut main, &outer)?;
    let at = tiff.write_table(&main, next)?;
    let header = tiff.put32(at);
    tiff.bytes[4..8].copy_from_slice(&header);
    Ok(tiff.bytes)
}
