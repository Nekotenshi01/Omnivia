//! Ce qui produit le son. Sous Windows, le lecteur du système ; ailleurs, une
//! horloge muette qui sert aux essais.

use std::path::Path;

/// Commande venue du clavier multimédia ou du système.
#[derive(Debug, Clone, Copy)]
pub enum Command {
    Play,
    Pause,
    Stop,
    Next,
    Previous,
}

/// Le système n’a pas voulu du fichier.
#[derive(Debug)]
pub struct Refused;

pub type Sink = Box<dyn Fn(Command) + Send>;

pub trait Backend {
    /// Charge un fichier, sans le lire. Un échec peut n’être signalé qu’ensuite.
    fn load(&mut self, path: &Path) -> Result<(), Refused>;
    fn play(&mut self);
    fn pause(&mut self);
    fn unload(&mut self);
    fn seek(&mut self, position_ms: i64);
    fn set_volume(&mut self, volume: f64);
    fn position_ms(&self) -> i64;
    /// Zéro si inconnue.
    fn duration_ms(&self) -> i64;
    fn take_ended(&mut self) -> bool;
    fn take_failed(&mut self) -> bool;
    fn describe(&mut self, _title: &str, _artist: &str, _playing: Option<bool>) {}
}

#[cfg(windows)]
mod windows {
    use std::path::Path;

    use omnivia_platform::audio::{Button, Player};

    use super::{Backend, Command, Refused, Sink};

    fn millis(secs: omnivia_platform::Result<f64>) -> i64 {
        secs.map_or(0, |s| (s * 1000.0) as i64)
    }

    impl Backend for Player {
        fn load(&mut self, path: &Path) -> Result<(), Refused> {
            Player::load(self, path).map_err(|_| Refused)
        }
        // Un refus du système se manifeste par l’état de lecture, pas ici.
        fn play(&mut self) {
            let _ = Player::play(self);
        }
        fn pause(&mut self) {
            let _ = Player::pause(self);
        }
        fn unload(&mut self) {
            let _ = Player::unload(self);
        }
        fn seek(&mut self, position_ms: i64) {
            let _ = self.seek_secs(position_ms as f64 / 1000.0);
        }
        fn set_volume(&mut self, volume: f64) {
            let _ = Player::set_volume(self, volume);
        }
        fn position_ms(&self) -> i64 {
            millis(self.position_secs())
        }
        fn duration_ms(&self) -> i64 {
            millis(self.duration_secs())
        }
        fn take_ended(&mut self) -> bool {
            Player::take_ended(self)
        }
        fn take_failed(&mut self) -> bool {
            Player::take_failed(self)
        }
        fn describe(&mut self, title: &str, artist: &str, playing: Option<bool>) {
            let _ = Player::describe(self, title, artist, playing);
        }
    }

    pub fn system(sink: Sink) -> Option<Box<dyn Backend>> {
        let player = Player::new().ok()?;
        // Sans les boutons multimédias, la lecture reste possible.
        let _ = player.on_buttons(move |button| {
            sink(match button {
                Button::Play => Command::Play,
                Button::Pause => Command::Pause,
                Button::Stop => Command::Stop,
                Button::Next => Command::Next,
                Button::Previous => Command::Previous,
            });
        });
        Some(Box::new(player))
    }
}

#[cfg(windows)]
pub use self::windows::system;

/// Horloge sans son : la position avance, la piste finit après sa durée.
#[cfg(not(windows))]
mod silent {
    use std::path::Path;
    use std::time::Instant;

    use super::{Backend, Refused, Sink};

    #[derive(Default)]
    pub struct Silent {
        duration_ms: i64,
        played_ms: i64,
        since: Option<Instant>,
        ended: bool,
    }

    /// Durée lue dans l’en-tête d’un WAV PCM ; une autre extension dure dix secondes.
    fn duration(path: &Path) -> Option<i64> {
        let bytes = std::fs::read(path).ok()?;
        if bytes.len() > 44 && bytes.starts_with(b"RIFF") {
            let rate = u32::from_le_bytes(bytes.get(28..32)?.try_into().ok()?);
            return Some((bytes.len() as i64 - 44) * 1000 / i64::from(rate.max(1)));
        }
        Some(10_000)
    }

    impl Backend for Silent {
        fn load(&mut self, path: &Path) -> Result<(), Refused> {
            *self = Self {
                duration_ms: duration(path).ok_or(Refused)?,
                ..Self::default()
            };
            Ok(())
        }
        fn play(&mut self) {
            self.since.get_or_insert_with(Instant::now);
        }
        fn pause(&mut self) {
            self.played_ms = self.position_ms();
            self.since = None;
        }
        fn unload(&mut self) {
            *self = Self::default();
        }
        fn seek(&mut self, position_ms: i64) {
            self.played_ms = position_ms.min(self.duration_ms);
            if self.since.is_some() {
                self.since = Some(Instant::now());
            }
        }
        fn set_volume(&mut self, _volume: f64) {}
        fn position_ms(&self) -> i64 {
            let running = self.since.map_or(0, |s| s.elapsed().as_millis() as i64);
            (self.played_ms + running).min(self.duration_ms)
        }
        fn duration_ms(&self) -> i64 {
            self.duration_ms
        }
        fn take_ended(&mut self) -> bool {
            let done =
                self.since.is_some() && !self.ended && self.position_ms() >= self.duration_ms;
            self.ended |= done;
            done
        }
        fn take_failed(&mut self) -> bool {
            false
        }
    }

    pub fn system(_sink: Sink) -> Option<Box<dyn Backend>> {
        Some(Box::new(Silent::default()))
    }
}

#[cfg(not(windows))]
pub use self::silent::system;
