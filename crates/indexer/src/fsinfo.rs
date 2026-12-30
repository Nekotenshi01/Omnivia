//! Ce que le système de fichiers dit d’une entrée, sans l’ouvrir en lecture.

use std::fs::Metadata;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Nanosecondes depuis 1970 ; les dates antérieures valent zéro.
pub fn nanos(time: std::io::Result<SystemTime>) -> Option<i64> {
    let since = time.ok()?.duration_since(UNIX_EPOCH).ok()?;
    i64::try_from(since.as_nanos()).ok()
}

pub fn seconds(time: std::io::Result<SystemTime>) -> Option<i64> {
    nanos(time).map(|n| n / 1_000_000_000)
}

#[cfg(windows)]
mod system {
    use super::*;
    use std::os::windows::fs::MetadataExt;

    const HIDDEN: u32 = 0x2;
    const SYSTEM: u32 = 0x4;
    // Contenu absent du disque : le lire déclencherait un téléchargement.
    const OFFLINE: u32 = 0x1000;
    const RECALL_ON_OPEN: u32 = 0x4_0000;
    const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;

    pub fn hidden(_name: &str, meta: &Metadata) -> bool {
        meta.file_attributes() & (HIDDEN | SYSTEM) != 0
    }

    pub fn online_only(meta: &Metadata) -> bool {
        meta.file_attributes() & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0
    }

    pub fn identity(path: &Path, _meta: &Metadata) -> Option<Vec<u8>> {
        omnivia_platform::fsinfo::file_identity(path)
    }

    pub fn lower_priority() {
        omnivia_platform::fsinfo::lower_thread_priority();
    }
}

#[cfg(not(windows))]
mod system {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    pub fn hidden(name: &str, _meta: &Metadata) -> bool {
        name.starts_with('.')
    }

    pub fn online_only(_meta: &Metadata) -> bool {
        false
    }

    pub fn identity(_path: &Path, meta: &Metadata) -> Option<Vec<u8>> {
        let mut identity = meta.dev().to_le_bytes().to_vec();
        identity.extend(meta.ino().to_le_bytes());
        Some(identity)
    }

    pub fn lower_priority() {}
}

pub use system::*;
