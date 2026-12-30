//! Lecteur musical : file, commandes et repli sur FFmpeg pour les formats que
//! le système n’ouvre pas. Le son est produit par un [`Backend`].

mod backend;
mod convert;

use std::path::PathBuf;

use omnivia_core::queue::{Queue, Repeat};
use serde::Serialize;

pub use backend::{system, Backend, Command, Refused, Sink};
pub use convert::Converter;

#[derive(Debug, Clone, Serialize)]
pub struct Track {
    pub id: i64,
    #[serde(skip)]
    pub path: PathBuf,
    /// Change quand le fichier change : sert à renouveler la pochette.
    pub modified: i64,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    #[default]
    Stopped,
    Playing,
    Paused,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Snapshot {
    pub state: State,
    pub track: Option<Track>,
    /// Indice de la piste dans la file.
    pub index: Option<usize>,
    pub position_ms: i64,
    pub duration_ms: i64,
    pub volume: f64,
    pub shuffle: bool,
    pub repeat: Repeat,
    /// Playlist d’où vient la file.
    pub playlist: Option<i64>,
    /// Titre de la dernière piste illisible.
    pub unreadable: Option<String>,
    /// Change quand la file change.
    pub revision: u64,
}

pub struct Controller {
    backend: Box<dyn Backend>,
    converter: Option<Converter>,
    queue: Queue,
    tracks: Vec<Track>,
    state: State,
    volume: f64,
    playlist: Option<i64>,
    /// La piste courante est lue depuis sa version convertie.
    converted: bool,
    failures: usize,
    unreadable: Option<String>,
    revision: u64,
}

impl Controller {
    pub fn new(backend: Box<dyn Backend>, converter: Option<Converter>, seed: u64) -> Self {
        let mut controller = Self {
            backend,
            converter,
            queue: Queue::new(seed),
            tracks: Vec::new(),
            state: State::Stopped,
            volume: 1.0,
            playlist: None,
            converted: false,
            failures: 0,
            unreadable: None,
            revision: 0,
        };
        controller.set_volume(1.0);
        controller
    }

    /// La piste courante passe par FFmpeg.
    pub fn converted(&self) -> bool {
        self.converted
    }

    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    pub fn snapshot(&self) -> Snapshot {
        let index = self.queue.index();
        let track = index.map(|i| self.tracks[i].clone());
        let loaded = self.state != State::Stopped;
        let known = track.as_ref().map_or(0, |t| t.duration_ms);
        Snapshot {
            state: self.state,
            index,
            position_ms: if loaded {
                self.backend.position_ms()
            } else {
                0
            },
            duration_ms: loaded
                .then(|| self.backend.duration_ms())
                .filter(|&d| d > 0)
                .unwrap_or(known),
            track,
            volume: self.volume,
            shuffle: self.queue.shuffle(),
            repeat: self.queue.repeat,
            playlist: self.playlist,
            unreadable: self.unreadable.clone(),
            revision: self.revision,
        }
    }

    /// Remplace la file et lit la piste `start`.
    pub fn play_tracks(&mut self, tracks: Vec<Track>, start: usize, playlist: Option<i64>) {
        if tracks.is_empty() {
            return;
        }
        // La file désigne les pistes par leur rang : deux fois la même reste possible.
        let ranks = (0..).take(tracks.len()).collect();
        self.tracks = tracks;
        self.playlist = playlist;
        self.queue.load(ranks, start);
        self.failures = 0;
        self.unreadable = None;
        self.revision += 1;
        self.open();
    }

    fn current(&self) -> Option<&Track> {
        self.queue.index().map(|i| &self.tracks[i])
    }

    /// Charge la piste courante et la lit.
    fn open(&mut self) {
        let Some(track) = self.current().cloned() else {
            self.stop();
            return;
        };
        self.converted = false;
        self.state = State::Playing;
        if self.backend.load(&track.path).is_ok() {
            self.backend.play();
            self.describe();
        } else {
            self.failed();
        }
    }

    /// Le système n’a pas ouvert la piste : la convertir, sinon passer à la suivante.
    fn failed(&mut self) {
        let Some(track) = self.current().cloned() else {
            return;
        };
        if !self.converted {
            let converted = self
                .converter
                .as_ref()
                .and_then(|converter| converter.convert(&track.path).ok());
            if let Some(file) = converted {
                self.converted = true;
                if self.backend.load(&file).is_ok() {
                    if self.state == State::Playing {
                        self.backend.play();
                    }
                    self.describe();
                    return;
                }
            }
        }
        self.unreadable = Some(track.title);
        self.failures += 1;
        // Une file entièrement illisible ne tourne pas sans fin.
        if self.failures < self.tracks.len() && self.queue.forward().is_some() {
            self.open();
        } else {
            self.stop();
        }
    }

    fn describe(&mut self) {
        let playing = match self.state {
            State::Playing => Some(true),
            State::Paused => Some(false),
            State::Stopped => None,
        };
        if let Some(i) = self.queue.index() {
            let track = &self.tracks[i];
            self.backend.describe(&track.title, &track.artist, playing);
        }
    }

    /// À appeler régulièrement : fin de piste et échecs de lecture.
    pub fn tick(&mut self) {
        if self.state == State::Stopped {
            return;
        }
        if self.backend.take_failed() {
            self.failed();
        } else if self.backend.take_ended() {
            self.failures = 0;
            if self.queue.advance().is_some() {
                self.open();
            } else {
                self.stop();
            }
        }
    }

    pub fn play(&mut self) {
        match self.state {
            State::Paused => {
                self.backend.play();
                self.state = State::Playing;
                self.describe();
            }
            State::Stopped => {
                self.failures = 0;
                self.open();
            }
            State::Playing => {}
        }
    }

    pub fn pause(&mut self) {
        if self.state == State::Playing {
            self.backend.pause();
            self.state = State::Paused;
            self.describe();
        }
    }

    pub fn toggle(&mut self) {
        if self.state == State::Playing {
            self.pause();
        } else {
            self.play();
        }
    }

    /// La file reste chargée ; le fichier est libéré.
    pub fn stop(&mut self) {
        self.backend.unload();
        self.state = State::Stopped;
        self.describe();
    }

    pub fn next(&mut self) {
        self.failures = 0;
        if self.queue.forward().is_some() {
            self.open();
        }
    }

    pub fn previous(&mut self) {
        self.failures = 0;
        if self.queue.backward().is_some() {
            self.open();
        }
    }

    /// Lit la piste d’indice `index` de la file.
    pub fn select(&mut self, index: usize) {
        self.failures = 0;
        if self.queue.select(index).is_some() {
            self.open();
        }
    }

    pub fn remove(&mut self, index: usize) {
        if index >= self.tracks.len() {
            return;
        }
        let current = self.queue.index() == Some(index);
        self.queue.remove(index);
        self.tracks.remove(index);
        // Les rangs suivants ont glissé d’une place.
        let ranks: Vec<i64> = (0..).take(self.tracks.len()).collect();
        let keep = self.queue.index();
        let shuffled = self.queue.shuffle();
        self.queue.load(ranks, keep.unwrap_or(0));
        self.queue.set_shuffle(shuffled);
        self.revision += 1;
        if current && self.state != State::Stopped {
            self.open();
        }
    }

    pub fn seek(&mut self, position_ms: i64) {
        if self.state != State::Stopped {
            self.backend.seek(position_ms.max(0));
        }
    }

    pub fn set_volume(&mut self, volume: f64) {
        if volume.is_finite() {
            self.volume = volume.clamp(0.0, 1.0);
            self.backend.set_volume(self.volume);
        }
    }

    pub fn set_shuffle(&mut self, shuffle: bool) {
        self.queue.set_shuffle(shuffle);
    }

    pub fn set_repeat(&mut self, repeat: Repeat) {
        self.queue.repeat = repeat;
    }
}

#[cfg(test)]
mod tests;
