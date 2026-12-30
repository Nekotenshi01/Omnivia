//! Blocs d’un PNG : seul le paquet XMP est remplacé.

use crate::{Error, Result};

const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
/// Mot-clé, puis : non compressé, méthode 0, langue et traduction vides.
const XMP_HEADER: &[u8] = b"XML:com.adobe.xmp\0\0\0\0\0";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub kind: [u8; 4],
    pub data: Vec<u8>,
}

pub fn parse(bytes: &[u8]) -> Result<Vec<Chunk>> {
    let mut rest = bytes.strip_prefix(SIGNATURE).ok_or(Error::Unreadable)?;
    let mut chunks = Vec::new();
    while !rest.is_empty() {
        let head = rest.get(..8).ok_or(Error::Unreadable)?;
        let size = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let data = rest.get(8..8 + size).ok_or(Error::Unreadable)?;
        chunks.push(Chunk {
            kind: [head[4], head[5], head[6], head[7]],
            data: data.to_vec(),
        });
        rest = rest.get(12 + size..).ok_or(Error::Unreadable)?;
    }
    Ok(chunks)
}

fn crc(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

pub fn build(chunks: &[Chunk]) -> Vec<u8> {
    let mut bytes = SIGNATURE.to_vec();
    for chunk in chunks {
        bytes.extend(u32::try_from(chunk.data.len()).unwrap_or(0).to_be_bytes());
        let start = bytes.len();
        bytes.extend(chunk.kind);
        bytes.extend(&chunk.data);
        let check = crc(&bytes[start..]);
        bytes.extend(check.to_be_bytes());
    }
    bytes
}

fn is_xmp(chunk: &Chunk) -> bool {
    &chunk.kind == b"iTXt" && chunk.data.starts_with(b"XML:com.adobe.xmp\0")
}

/// Le paquet XMP, s’il n’est pas compressé.
pub fn xmp(chunks: &[Chunk]) -> Option<&[u8]> {
    chunks
        .iter()
        .find(|c| is_xmp(c))?
        .data
        .strip_prefix(XMP_HEADER)
}

pub fn set_xmp(chunks: &mut Vec<Chunk>, packet: &str) -> Result<()> {
    let chunk = Chunk {
        kind: *b"iTXt",
        data: [XMP_HEADER, packet.as_bytes()].concat(),
    };
    match chunks.iter().position(is_xmp) {
        Some(at) if chunks[at].data.starts_with(XMP_HEADER) => chunks[at] = chunk,
        // Un paquet compressé serait perdu : on s’abstient.
        Some(_) => return Err(Error::Unsupported),
        None => chunks.insert(1.min(chunks.len()), chunk),
    }
    Ok(())
}
