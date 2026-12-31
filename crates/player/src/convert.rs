//! Conversion d’une piste en WAV par le FFmpeg fourni avec l’application,
//! pour les formats que le système n’ouvre pas. L’original n’est jamais modifié.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct Converter {
    program: PathBuf,
    folder: PathBuf,
}

impl Converter {
    /// `folder` ne contient que des copies temporaires : il est vidé au départ.
    /// `None` si le programme n’est pas là.
    pub fn new(program: PathBuf, folder: PathBuf) -> Option<Self> {
        if !program.is_file() {
            return None;
        }
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).ok()?;
        Some(Self { program, folder })
    }

    pub fn convert(&self, source: &Path) -> std::io::Result<PathBuf> {
        // Une seule copie à la fois ; le nom change pour ne pas heurter un fichier encore ouvert.
        for old in std::fs::read_dir(&self.folder)?.flatten() {
            let _ = std::fs::remove_file(old.path());
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let target = self.folder.join(format!("lecture-{stamp}.wav"));
        decode(&self.program, source, &target, &[], &[])?;
        Ok(target)
    }
}

/// Lance FFmpeg : `before` précède le fichier lu, `after` règle le WAV produit.
/// Un résultat incomplet est effacé.
pub(crate) fn decode(
    program: &Path,
    source: &Path,
    target: &Path,
    before: &[&str],
    after: &[&str],
) -> std::io::Result<()> {
    let mut input = OsString::from("file:");
    input.push(source);
    let mut command = Command::new(program);
    command
        .args(["-nostdin", "-v", "error", "-y"])
        .args(before)
        .arg("-i")
        .arg(input)
        .args(["-vn", "-c:a", "pcm_s16le"])
        .args(after)
        .arg(target)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    if command.status()?.success() {
        Ok(())
    } else {
        let _ = std::fs::remove_file(target);
        Err(std::io::ErrorKind::InvalidData.into())
    }
}
