//! Découpage d’un JPEG en segments, pour remplacer un bloc sans toucher à l’image.

use crate::{Error, Result};

pub const APP1: u8 = 0xE1;
pub const APP13: u8 = 0xED;
pub const XMP_ID: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
pub const EXIF_ID: &[u8] = b"Exif\0\0";
pub const PHOTOSHOP_ID: &[u8] = b"Photoshop 3.0\0";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub marker: u8,
    pub data: Vec<u8>,
}

#[derive(Debug)]
pub struct Jpeg {
    pub segments: Vec<Segment>,
    /// Les données d’image, à partir de `SOS`, recopiées telles quelles.
    pub tail: Vec<u8>,
}

impl Jpeg {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if !bytes.starts_with(&[0xFF, 0xD8]) {
            return Err(Error::Unreadable);
        }
        let mut at = 2;
        let mut segments = Vec::new();
        loop {
            if bytes.get(at) != Some(&0xFF) {
                return Err(Error::Unreadable);
            }
            let marker = *bytes.get(at + 1).ok_or(Error::Unreadable)?;
            match marker {
                0xFF => at += 1,
                0xDA | 0xD9 => {
                    return Ok(Self {
                        segments,
                        tail: bytes[at..].to_vec(),
                    })
                }
                _ => {
                    let size = bytes
                        .get(at + 2..at + 4)
                        .map(|b| usize::from(u16::from_be_bytes([b[0], b[1]])))
                        .filter(|size| *size >= 2)
                        .ok_or(Error::Unreadable)?;
                    let data = bytes.get(at + 4..at + 2 + size).ok_or(Error::Unreadable)?;
                    segments.push(Segment {
                        marker,
                        data: data.to_vec(),
                    });
                    at += 2 + size;
                }
            }
        }
    }

    pub fn build(&self) -> Result<Vec<u8>> {
        let mut bytes = vec![0xFF, 0xD8];
        for segment in &self.segments {
            let size = u16::try_from(segment.data.len() + 2)
                .map_err(|_| Error::Unsafe("bloc trop grand".into()))?;
            bytes.extend([0xFF, segment.marker]);
            bytes.extend(size.to_be_bytes());
            bytes.extend(&segment.data);
        }
        bytes.extend(&self.tail);
        Ok(bytes)
    }

    /// Contenu d’un bloc identifié par son en-tête, sans cet en-tête.
    pub fn block(&self, marker: u8, id: &[u8]) -> Option<&[u8]> {
        self.segments
            .iter()
            .filter(|s| s.marker == marker)
            .find_map(|s| s.data.strip_prefix(id))
    }

    /// Remplace le bloc, ou l’ajoute après les en-têtes existants.
    pub fn set_block(&mut self, marker: u8, id: &[u8], content: &[u8]) {
        let data = [id, content].concat();
        if let Some(segment) = self
            .segments
            .iter_mut()
            .find(|s| s.marker == marker && s.data.starts_with(id))
        {
            segment.data = data;
            return;
        }
        let after = self
            .segments
            .iter()
            .rposition(|s| (0xE0..=0xEF).contains(&s.marker))
            .map_or(0, |i| i + 1);
        self.segments.insert(after, Segment { marker, data });
    }
}
