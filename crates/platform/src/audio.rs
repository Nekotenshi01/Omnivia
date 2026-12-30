//! Lecture audio par `MediaPlayer` de Windows, hors de la WebView : elle survit
//! à la fermeture de la fenêtre. Les touches et le panneau multimédias de
//! Windows passent par les commandes de transport du système.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Media::Core::MediaSource;
use windows::Media::Playback::{
    IMediaPlaybackSource, MediaPlaybackState, MediaPlayer, MediaPlayerFailedEventArgs,
};
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
    SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
};
use windows::Storage::StorageFile;
use windows_core::{IInspectable, HSTRING};

use crate::{Error, Result};

/// Bouton pressé sur le clavier ou dans le panneau multimédia de Windows.
#[derive(Debug, Clone, Copy)]
pub enum Button {
    Play,
    Pause,
    Stop,
    Next,
    Previous,
}

#[derive(Default)]
struct Flags {
    ended: AtomicBool,
    failed: AtomicBool,
}

pub struct Player(MediaPlayer, Arc<Flags>);

impl Player {
    pub fn new() -> Result<Self> {
        let player = MediaPlayer::new()?;
        let flags = Arc::new(Flags::default());
        let ended = Arc::clone(&flags);
        player.MediaEnded(&TypedEventHandler::<MediaPlayer, IInspectable>::new(
            move |_, _| {
                ended.ended.store(true, Ordering::SeqCst);
                Ok(())
            },
        ))?;
        let failed = Arc::clone(&flags);
        player.MediaFailed(
            &TypedEventHandler::<MediaPlayer, MediaPlayerFailedEventArgs>::new(move |_, _| {
                failed.failed.store(true, Ordering::SeqCst);
                Ok(())
            }),
        )?;
        Ok(Self(player, flags))
    }

    /// Branche les boutons multimédias du système sur `pressed`.
    pub fn on_buttons(&self, pressed: impl Fn(Button) + Send + 'static) -> Result<()> {
        self.0.CommandManager()?.SetIsEnabled(false)?;
        let controls = self.controls()?;
        controls.SetIsEnabled(true)?;
        controls.SetIsPlayEnabled(true)?;
        controls.SetIsPauseEnabled(true)?;
        controls.SetIsStopEnabled(true)?;
        controls.SetIsNextEnabled(true)?;
        controls.SetIsPreviousEnabled(true)?;
        controls.ButtonPressed(&TypedEventHandler::<
            SystemMediaTransportControls,
            SystemMediaTransportControlsButtonPressedEventArgs,
        >::new(move |_, args| {
            if let Some(args) = args.as_ref() {
                let button = match args.Button()? {
                    SystemMediaTransportControlsButton::Play => Some(Button::Play),
                    SystemMediaTransportControlsButton::Pause => Some(Button::Pause),
                    SystemMediaTransportControlsButton::Stop => Some(Button::Stop),
                    SystemMediaTransportControlsButton::Next => Some(Button::Next),
                    SystemMediaTransportControlsButton::Previous => Some(Button::Previous),
                    _ => None,
                };
                if let Some(button) = button {
                    pressed(button);
                }
            }
            Ok(())
        }))?;
        Ok(())
    }

    fn controls(&self) -> Result<SystemMediaTransportControls> {
        Ok(self.0.SystemMediaTransportControls()?)
    }

    /// Titre et artiste montrés par Windows, avec l’état de lecture.
    pub fn describe(&self, title: &str, artist: &str, playing: Option<bool>) -> Result<()> {
        let controls = self.controls()?;
        controls.SetPlaybackStatus(match playing {
            Some(true) => MediaPlaybackStatus::Playing,
            Some(false) => MediaPlaybackStatus::Paused,
            None => MediaPlaybackStatus::Stopped,
        })?;
        let display = controls.DisplayUpdater()?;
        display.SetType(MediaPlaybackType::Music)?;
        let music = display.MusicProperties()?;
        music.SetTitle(&HSTRING::from(title))?;
        music.SetArtist(&HSTRING::from(artist))?;
        display.Update()?;
        Ok(())
    }

    /// Charge un fichier local. Ne pas appeler sur le fil d’interface.
    pub fn load(&self, path: &Path) -> Result<()> {
        if !path.is_file() {
            return Err(Error::NotFound);
        }
        let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.get()?;
        self.1.ended.store(false, Ordering::SeqCst);
        self.1.failed.store(false, Ordering::SeqCst);
        self.0
            .SetSource(&MediaSource::CreateFromStorageFile(&file)?)?;
        Ok(())
    }

    /// Charge un fichier local et démarre la lecture.
    pub fn play_file(&self, path: &Path) -> Result<()> {
        self.load(path)?;
        self.play()
    }

    pub fn play(&self) -> Result<()> {
        Ok(self.0.Play()?)
    }

    pub fn pause(&self) -> Result<()> {
        Ok(self.0.Pause()?)
    }

    /// Libère le fichier.
    pub fn unload(&self) -> Result<()> {
        self.0.Pause()?;
        self.0.SetSource(None::<&IMediaPlaybackSource>)?;
        self.1.ended.store(false, Ordering::SeqCst);
        self.1.failed.store(false, Ordering::SeqCst);
        Ok(())
    }

    pub fn toggle(&self) -> Result<()> {
        if self.is_playing()? {
            self.pause()
        } else {
            self.play()
        }
    }

    pub fn is_playing(&self) -> Result<bool> {
        Ok(self.0.PlaybackSession()?.PlaybackState()? == MediaPlaybackState::Playing)
    }

    /// Vrai une seule fois après la fin de la piste.
    pub fn take_ended(&self) -> bool {
        self.1.ended.swap(false, Ordering::SeqCst)
    }

    /// Vrai une seule fois après un échec de lecture.
    pub fn take_failed(&self) -> bool {
        self.1.failed.swap(false, Ordering::SeqCst)
    }

    /// Position en secondes (unité Windows : 100 ns).
    pub fn position_secs(&self) -> Result<f64> {
        Ok(self.0.PlaybackSession()?.Position()?.Duration as f64 / 1e7)
    }

    pub fn duration_secs(&self) -> Result<f64> {
        Ok(self.0.PlaybackSession()?.NaturalDuration()?.Duration as f64 / 1e7)
    }

    pub fn seek_secs(&self, secs: f64) -> Result<()> {
        let ticks = TimeSpan {
            Duration: (secs.max(0.0) * 1e7) as i64,
        };
        Ok(self.0.PlaybackSession()?.SetPosition(ticks)?)
    }

    pub fn set_volume(&self, volume: f64) -> Result<()> {
        Ok(self.0.SetVolume(volume.clamp(0.0, 1.0))?)
    }
}
