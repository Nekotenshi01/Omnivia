//! IPTC (IIM) rangé dans le bloc Photoshop d’un JPEG.

use crate::{clean, Error, Fields, Result, Tag};

const IPTC_RESOURCE: u16 = 0x0404;
/// Empreinte du bloc IPTC posée par certains logiciels : retirée après écriture.
const DIGEST_RESOURCE: u16 = 0x0425;
const UTF8: &[u8] = b"\x1b%G";

struct Resource {
    /// En-tête jusqu’à la taille exclue : « 8BIM », numéro, nom.
    head: Vec<u8>,
    id: u16,
    data: Vec<u8>,
}

#[derive(Clone)]
struct Dataset {
    record: u8,
    number: u8,
    data: Vec<u8>,
}

fn resources(mut bytes: &[u8]) -> Result<Vec<Resource>> {
    let mut found = Vec::new();
    while bytes.starts_with(b"8BIM") {
        let id = bytes.get(4..6).ok_or(Error::Unreadable)?;
        let id = u16::from_be_bytes([id[0], id[1]]);
        let name = usize::from(*bytes.get(6).ok_or(Error::Unreadable)?);
        let head = 6 + (1 + name).next_multiple_of(2);
        let size = bytes.get(head..head + 4).ok_or(Error::Unreadable)?;
        let size = u32::from_be_bytes([size[0], size[1], size[2], size[3]]) as usize;
        let data = bytes
            .get(head + 4..head + 4 + size)
            .ok_or(Error::Unreadable)?;
        found.push(Resource {
            head: bytes[..head].to_vec(),
            id,
            data: data.to_vec(),
        });
        bytes = bytes
            .get(head + 4 + size.next_multiple_of(2)..)
            .unwrap_or_default();
    }
    Ok(found)
}

fn datasets(mut bytes: &[u8]) -> Result<Vec<Dataset>> {
    let mut found = Vec::new();
    while bytes.first() == Some(&0x1C) {
        let head = bytes.get(..5).ok_or(Error::Unreadable)?;
        let size = usize::from(u16::from_be_bytes([head[3], head[4]]));
        // Les tailles étendues (bit de poids fort) ne sont pas prises en charge.
        if size > 0x7FFF {
            return Err(Error::Unsupported);
        }
        let data = bytes.get(5..5 + size).ok_or(Error::Unreadable)?;
        found.push(Dataset {
            record: head[1],
            number: head[2],
            data: data.to_vec(),
        });
        bytes = &bytes[5 + size..];
    }
    Ok(found)
}

fn iptc(photoshop: &[u8]) -> Result<Vec<Dataset>> {
    match resources(photoshop)?
        .into_iter()
        .find(|r| r.id == IPTC_RESOURCE)
    {
        Some(resource) => datasets(&resource.data),
        None => Ok(Vec::new()),
    }
}

/// UTF-8 si possible, sinon Latin-1 (l’usage ancien).
fn decode(bytes: &[u8]) -> String {
    std::str::from_utf8(bytes).map_or_else(
        |_| bytes.iter().map(|b| char::from(*b)).collect(),
        str::to_owned,
    )
}

fn name(number: u8) -> String {
    match number {
        5 => "ObjectName",
        25 => "Keywords",
        55 => "DateCreated",
        60 => "TimeCreated",
        80 => "By-line",
        90 => "City",
        101 => "Country",
        105 => "Headline",
        116 => "CopyrightNotice",
        120 => "Caption-Abstract",
        _ => return format!("2:{number}"),
    }
    .to_owned()
}

pub fn read(photoshop: &[u8], fields: &mut Fields, tags: &mut Vec<Tag>) {
    let Ok(sets) = iptc(photoshop) else { return };
    let get = |number: u8| {
        sets.iter()
            .find(|d| d.record == 2 && d.number == number)
            .and_then(|d| clean(&decode(&d.data)))
    };
    let date = get(55).and_then(|date| {
        let time = get(60).map(|t| t.chars().take(6).collect::<String>());
        omnivia_core::date::normalize(&match time {
            Some(time) => format!("{date} {time}"),
            None => date,
        })
    });
    fields.or(&Fields {
        title: get(5),
        author: get(80),
        description: get(120),
        comment: None,
        date,
    });
    tags.extend(
        sets.iter()
            .filter(|d| d.record == 2 && d.number != 0)
            .filter_map(|d| {
                Some(Tag {
                    group: "iptc",
                    name: name(d.number),
                    value: clean(&decode(&d.data))?,
                })
            }),
    );
}

/// Coupe à la taille permise, sans couper un caractère.
fn limit(text: &str, bytes: usize) -> &str {
    let mut end = bytes.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// Bloc Photoshop mis à jour. `truncated` : une valeur dépassait la norme IPTC.
pub fn update(existing: Option<&[u8]>, changes: &Fields, truncated: &mut bool) -> Result<Vec<u8>> {
    let mut all = resources(existing.unwrap_or_default())?;
    let mut sets = all
        .iter()
        .find(|r| r.id == IPTC_RESOURCE)
        .map_or_else(|| Ok(Vec::new()), |r| datasets(&r.data))?;
    // Tout est réécrit en UTF-8, pour ne pas mélanger deux codages.
    for set in sets.iter_mut().filter(|d| d.record == 2 && d.number != 0) {
        set.data = decode(&set.data).into_bytes();
    }
    sets.retain(|d| !(d.record == 1 && d.number == 90));
    sets.push(Dataset {
        record: 1,
        number: 90,
        data: UTF8.to_vec(),
    });
    if !sets.iter().any(|d| d.record == 2 && d.number == 0) {
        sets.push(Dataset {
            record: 2,
            number: 0,
            data: vec![0, 4],
        });
    }
    let mut set = |number: u8, value: Option<&str>, max: usize| {
        let Some(value) = value else { return };
        sets.retain(|d| !(d.record == 2 && d.number == number));
        let cut = limit(value, max);
        *truncated |= cut.len() < value.len();
        if !cut.is_empty() {
            sets.push(Dataset {
                record: 2,
                number,
                data: cut.as_bytes().to_vec(),
            });
        }
    };
    set(5, changes.title.as_deref(), 64);
    set(80, changes.author.as_deref(), 32);
    set(120, changes.description.as_deref(), 2000);
    if let Some(date) = changes.date.as_deref() {
        let digits: String = date.chars().filter(char::is_ascii_digit).collect();
        set(55, Some(digits.get(..8).unwrap_or("")), 8);
        set(60, Some(digits.get(8..14).unwrap_or("")), 11);
    }
    sets.sort_by_key(|d| (d.record, d.number));
    let mut data = Vec::new();
    for d in &sets {
        data.extend([0x1C, d.record, d.number]);
        data.extend(u16::try_from(d.data.len()).unwrap_or(0).to_be_bytes());
        data.extend(&d.data);
    }
    match all.iter_mut().find(|r| r.id == IPTC_RESOURCE) {
        Some(resource) => resource.data = data,
        None => all.push(Resource {
            head: b"8BIM\x04\x04\0\0".to_vec(),
            id: IPTC_RESOURCE,
            data,
        }),
    }
    let mut out = Vec::new();
    for r in all.iter().filter(|r| r.id != DIGEST_RESOURCE) {
        out.extend(&r.head);
        out.extend(u32::try_from(r.data.len()).unwrap_or(0).to_be_bytes());
        out.extend(&r.data);
        if r.data.len() % 2 == 1 {
            out.push(0);
        }
    }
    Ok(out)
}
