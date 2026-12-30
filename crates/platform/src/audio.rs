//! Lecture audio par `MediaPlayer` de Windows, hors de la WebView : elle survit
//! à la fermeture de la fenêtre et gère les touches multimédias du système.

use std::path::Path;

use windows::Media::Core::MediaSource;
use windows::Media::Playback::{MediaPlaybackState, MediaPlayer};
use windows::Storage::StorageFile;
use windows_core::HSTRING;

use crate::{Error, Result};

pub struct Player(MediaPlayer);

impl Player {
    pub fn new() -> Result<Self> {
        Ok(Self(MediaPlayer::new()?))
    }

    /// Charge un fichier local et démarre la lecture. Ne pas appeler sur le fil d’interface.
    pub fn play_file(&self, path: &Path) -> Result<()> {
        if !path.is_file() {
            return Err(Error::NotFound);
        }
        let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.get()?;
        self.0
            .SetSource(&MediaSource::CreateFromStorageFile(&file)?)?;
        self.0.Play()?;
        Ok(())
    }

    pub fn toggle(&self) -> Result<()> {
        if self.is_playing()? {
            self.0.Pause()?;
        } else {
            self.0.Play()?;
        }
        Ok(())
    }

    pub fn is_playing(&self) -> Result<bool> {
        Ok(self.0.PlaybackSession()?.PlaybackState()? == MediaPlaybackState::Playing)
    }

    /// Position en secondes (unité Windows : 100 ns).
    pub fn position_secs(&self) -> Result<f64> {
        Ok(self.0.PlaybackSession()?.Position()?.Duration as f64 / 1e7)
    }
}
