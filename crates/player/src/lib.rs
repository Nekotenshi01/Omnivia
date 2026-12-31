//! Lecteur musical : file, commandes et repli sur FFmpeg pour les formats que
//! le système n’ouvre pas. Le son est produit par un [`Backend`].

mod backend;
mod convert;
pub mod spectrum;

use std::path::PathBuf;

use omnivia_core::queue::{Fact, Queue, Repeat, Shuffle};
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

/// Une piste mise en attente : elle passe avant la suite de la liste.
#[derive(Debug, Clone, Serialize)]
pub struct Waiting {
    #[serde(flatten)]
    pub track: Track,
    /// Les prioritaires passent avant les autres pistes en attente.
    pub priority: bool,
    /// Mise en file par l’utilisateur, et pas seulement rendue prioritaire.
    #[serde(skip)]
    queued: bool,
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
    /// Indice de la piste dans la liste ; absent pour une piste venue de la file d’attente.
    pub index: Option<usize>,
    pub position_ms: i64,
    pub duration_ms: i64,
    pub volume: f64,
    pub shuffle: Shuffle,
    pub repeat: Repeat,
    /// Playlist d’où vient la file.
    pub playlist: Option<i64>,
    /// Titre de la dernière piste illisible.
    pub unreadable: Option<String>,
    /// Identifiants des pistes prioritaires en attente.
    pub priority: Vec<i64>,
    /// Nombre de pistes en attente, prioritaires comprises.
    pub waiting: usize,
    /// Change quand la liste ou la file d’attente change.
    pub revision: u64,
}

pub struct Controller {
    backend: Box<dyn Backend>,
    converter: Option<Converter>,
    queue: Queue,
    tracks: Vec<Track>,
    /// File d’attente, prioritaires en tête.
    waiting: Vec<Waiting>,
    /// Piste sortie de la file d’attente ; la liste reprend après elle.
    detour: Option<Track>,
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
            waiting: Vec::new(),
            detour: None,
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
        let index = self.queue.index().filter(|_| self.detour.is_none());
        let track = self.current().cloned();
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
            priority: self
                .waiting
                .iter()
                .filter(|w| w.priority)
                .map(|w| w.track.id)
                .collect(),
            waiting: self.waiting.len(),
            revision: self.revision,
        }
    }

    /// Remplace la file et lit la piste `start`.
    pub fn play_tracks(&mut self, tracks: Vec<Track>, start: usize, playlist: Option<i64>) {
        let shuffle = self.queue.shuffle();
        self.play_list(tracks, Some(start), playlist, shuffle, Vec::new());
    }

    /// Comme [`Self::play_tracks`], avec un ordre d’écoute ; sans `start`, la
    /// première piste suit cet ordre. `facts` : voir [`Self::set_shuffle`].
    pub fn play_list(
        &mut self,
        tracks: Vec<Track>,
        start: Option<usize>,
        playlist: Option<i64>,
        shuffle: Shuffle,
        facts: Vec<Fact>,
    ) {
        if tracks.is_empty() {
            return;
        }
        // La file désigne les pistes par leur rang : deux fois la même reste possible.
        let ranks = (0..).take(tracks.len()).collect();
        self.tracks = tracks;
        self.playlist = playlist;
        self.detour = None;
        self.queue.load(ranks, start.unwrap_or(0));
        self.set_shuffle(shuffle, facts);
        if start.is_none() {
            self.queue.begin();
        }
        self.failures = 0;
        self.unreadable = None;
        self.revision += 1;
        self.open();
    }

    fn current(&self) -> Option<&Track> {
        self.detour
            .as_ref()
            .or_else(|| self.queue.index().map(|i| &self.tracks[i]))
    }

    /// Passe à la suite : la file d’attente d’abord, puis la liste. `asked` :
    /// demandé par l’utilisateur, et non par la fin de la piste.
    fn step(&mut self, asked: bool) -> bool {
        if !self.waiting.is_empty() {
            self.detour = Some(self.waiting.remove(0).track);
            self.revision += 1;
            return true;
        }
        let next = if asked {
            self.queue.forward()
        } else {
            self.queue.advance()
        };
        if next.is_some() {
            self.detour = None;
        }
        next.is_some()
    }

    pub fn waiting(&self) -> &[Waiting] {
        &self.waiting
    }

    /// Ajoute à la fin de la file d’attente.
    pub fn enqueue(&mut self, tracks: Vec<Track>) {
        self.waiting.extend(tracks.into_iter().map(|track| Waiting {
            track,
            priority: false,
            queued: true,
        }));
        self.revision += 1;
    }

    /// Rend une piste prioritaire, après celles qui le sont déjà ; ou l’annule.
    pub fn toggle_priority(&mut self, track: Track) {
        self.revision += 1;
        let found = self.waiting.iter().position(|w| w.track.id == track.id);
        let old = found.map(|i| self.waiting.remove(i));
        let queued = old.as_ref().is_some_and(|w| w.queued);
        let priority = !old.is_some_and(|w| w.priority);
        // Ajoutée à la file avant d’être prioritaire, elle y garde une place.
        if priority || queued {
            let at = self.waiting.iter().filter(|w| w.priority).count();
            self.waiting.insert(
                at,
                Waiting {
                    track,
                    priority,
                    queued,
                },
            );
        }
    }

    /// Reporte un favori ajouté ou retiré dans l’ordre d’écoute en cours.
    pub fn set_favorite(&mut self, id: i64, favorite: bool) {
        for (index, track) in self.tracks.iter().enumerate() {
            if track.id == id {
                self.queue.set_favorite(index, favorite);
            }
        }
    }

    pub fn dequeue(&mut self, index: usize) {
        if index < self.waiting.len() {
            self.waiting.remove(index);
            self.revision += 1;
        }
    }

    pub fn clear_waiting(&mut self) {
        self.waiting.clear();
        self.revision += 1;
    }

    /// Lit tout de suite une piste de la file d’attente.
    pub fn play_waiting(&mut self, index: usize) {
        if index < self.waiting.len() {
            self.failures = 0;
            self.detour = Some(self.waiting.remove(index).track);
            self.revision += 1;
            self.open();
        }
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
        // Une liste entièrement illisible ne tourne pas sans fin ; la file
        // d’attente, elle, se vide.
        let waited = self.detour.is_some();
        self.failures += usize::from(!waited);
        let more = waited || !self.waiting.is_empty() || self.failures < self.tracks.len();
        if more && self.step(true) {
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
        if let Some(track) = self.current().cloned() {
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
            if self.step(false) {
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
                if self.current().is_some() || self.step(true) {
                    self.open();
                }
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
        if self.step(true) {
            self.open();
        }
    }

    pub fn previous(&mut self) {
        self.failures = 0;
        // Depuis la file d’attente, on revient à la piste qu’elle a suivie.
        let back = match self.detour.take() {
            Some(track) if self.tracks.is_empty() => {
                self.detour = Some(track);
                true
            }
            Some(_) => true,
            None => self.queue.backward().is_some(),
        };
        if back {
            self.open();
        }
    }

    /// Lit la piste d’indice `index` de la file.
    pub fn select(&mut self, index: usize) {
        self.failures = 0;
        if self.queue.select(index).is_some() {
            self.detour = None;
            self.open();
        }
    }

    pub fn remove(&mut self, index: usize) {
        if index >= self.tracks.len() {
            return;
        }
        let current = self.detour.is_none() && self.queue.index() == Some(index);
        self.queue.remove(index);
        self.tracks.remove(index);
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

    /// `facts` : écoutes et favoris des pistes de [`Self::tracks`], dans cet ordre.
    pub fn set_shuffle(&mut self, shuffle: Shuffle, facts: Vec<Fact>) {
        self.queue.set_facts(facts);
        self.queue.set_shuffle(shuffle);
    }

    pub fn set_repeat(&mut self, repeat: Repeat) {
        self.queue.repeat = repeat;
    }
}

#[cfg(test)]
mod tests;
