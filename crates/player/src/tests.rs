use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::*;

#[derive(Default)]
struct Log {
    loaded: Vec<String>,
    ended: bool,
    failed: bool,
}

/// Refuse les fichiers « .bad » dès le chargement.
struct Fake(Rc<RefCell<Log>>);

impl Backend for Fake {
    fn load(&mut self, path: &Path) -> Result<(), Refused> {
        let name = path
            .file_name()
            .expect("nom")
            .to_string_lossy()
            .into_owned();
        if name.ends_with(".bad") {
            return Err(Refused);
        }
        self.0.borrow_mut().loaded.push(name);
        Ok(())
    }
    fn play(&mut self) {}
    fn pause(&mut self) {}
    fn unload(&mut self) {}
    fn seek(&mut self, _position_ms: i64) {}
    fn set_volume(&mut self, _volume: f64) {}
    fn position_ms(&self) -> i64 {
        1234
    }
    fn duration_ms(&self) -> i64 {
        0
    }
    fn take_ended(&mut self) -> bool {
        std::mem::take(&mut self.0.borrow_mut().ended)
    }
    fn take_failed(&mut self) -> bool {
        std::mem::take(&mut self.0.borrow_mut().failed)
    }
}

fn track(name: &str) -> Track {
    Track {
        id: 1,
        path: PathBuf::from(name),
        modified: 0,
        title: name.into(),
        artist: String::new(),
        album: String::new(),
        duration_ms: 5000,
    }
}

fn player(names: &[&str], start: usize) -> (Controller, Rc<RefCell<Log>>) {
    let log = Rc::new(RefCell::new(Log::default()));
    let mut controller = Controller::new(Box::new(Fake(Rc::clone(&log))), None, 7);
    controller.play_tracks(names.iter().map(|n| track(n)).collect(), start, None);
    (controller, log)
}

fn title(controller: &Controller) -> String {
    controller.snapshot().track.expect("piste").title
}

#[test]
fn enchainement_pause_et_arret() {
    let (mut c, log) = player(&["a", "b"], 0);
    assert_eq!(
        (c.snapshot().state, c.snapshot().duration_ms),
        (State::Playing, 5000)
    );
    c.toggle();
    assert_eq!(c.snapshot().state, State::Paused);
    c.toggle();
    log.borrow_mut().ended = true;
    c.tick();
    assert_eq!(title(&c), "b");
    log.borrow_mut().ended = true;
    c.tick();
    assert_eq!(
        (c.snapshot().state, c.snapshot().position_ms),
        (State::Stopped, 0)
    );
    c.play();
    assert_eq!(c.snapshot().state, State::Playing);
    c.next();
    c.previous();
    assert_eq!(log.borrow().loaded, ["a", "b", "b", "a", "b"]);
}

#[test]
fn retrait_de_la_file() {
    let (mut c, _) = player(&["a", "b", "c"], 1);
    c.remove(0);
    assert_eq!((title(&c), c.snapshot().index), ("b".into(), Some(0)));
    c.remove(0);
    assert_eq!(title(&c), "c");
    c.remove(0);
    assert_eq!((c.snapshot().state, c.tracks().len()), (State::Stopped, 0));
}

fn numbered(id: i64, name: &str) -> Track {
    Track { id, ..track(name) }
}

#[test]
fn file_d_attente_et_priorites_avant_la_liste() {
    let (mut c, log) = player(&["a", "b"], 0);
    let end = |c: &mut Controller| {
        log.borrow_mut().ended = true;
        c.tick();
    };
    c.enqueue(vec![numbered(10, "x"), numbered(11, "y")]);
    c.toggle_priority(numbered(20, "p"));
    c.toggle_priority(numbered(21, "q"));
    // Déjà en attente : elle passe devant, sans doublon.
    c.toggle_priority(numbered(11, "y"));
    assert_eq!(c.snapshot().priority, [20, 21, 11]);
    // Annulée, elle redevient une piste en attente ordinaire, puis repasse devant.
    c.toggle_priority(numbered(11, "y"));
    assert_eq!(
        (c.snapshot().priority, c.waiting().len()),
        (vec![20, 21], 4)
    );
    c.toggle_priority(numbered(11, "y"));
    // Un second appui annule.
    c.toggle_priority(numbered(21, "q"));
    assert_eq!((c.snapshot().waiting, c.snapshot().index), (3, Some(0)));
    let mut heard = Vec::new();
    for _ in 0..4 {
        end(&mut c);
        heard.push(title(&c));
    }
    assert_eq!(heard, ["p", "y", "x", "b"]);
    assert_eq!((c.snapshot().index, c.snapshot().waiting), (Some(1), 0));
    // « Répéter la piste » laisse passer une priorité, puis reprend.
    c.set_repeat(Repeat::One);
    c.toggle_priority(numbered(20, "p"));
    end(&mut c);
    assert_eq!((title(&c), c.snapshot().index), ("p".into(), None));
    end(&mut c);
    assert_eq!(title(&c), "b");
    // « Précédent » depuis la file d’attente rend la piste d’avant.
    c.enqueue(vec![numbered(10, "x")]);
    c.next();
    c.previous();
    assert_eq!(title(&c), "b");
}

#[test]
fn file_d_attente_sans_liste() {
    let log = Rc::new(RefCell::new(Log::default()));
    let mut c = Controller::new(Box::new(Fake(Rc::clone(&log))), None, 7);
    c.play();
    assert_eq!(c.snapshot().state, State::Stopped);
    c.enqueue(vec![track("illisible.bad"), track("x"), track("y")]);
    c.play();
    assert_eq!(
        (title(&c), c.snapshot().state),
        ("x".into(), State::Playing)
    );
    c.play_waiting(0);
    assert_eq!(title(&c), "y");
    log.borrow_mut().ended = true;
    c.tick();
    assert_eq!(
        (title(&c), c.snapshot().state),
        ("y".into(), State::Stopped)
    );
    c.enqueue(vec![track("z")]);
    c.dequeue(0);
    c.clear_waiting();
    assert_eq!(c.snapshot().waiting, 0);
}

#[test]
fn spectre_d_un_extrait_par_ffmpeg() {
    use crate::spectrum::{tests as sound, Spectrum, BANDS, RATE, SECONDS};
    let Some(program) = std::env::var_os("OMNIVIA_FFMPEG").map(PathBuf::from) else {
        println!("NON VÉRIFIÉ : OMNIVIA_FFMPEG absent");
        return;
    };
    let folder = std::env::temp_dir().join(format!("omnivia-spectre-{}", std::process::id()));
    let spectrum = Spectrum::new(program, folder.join("spectre")).expect("ffmpeg");
    let source = folder.join("note été.wav");
    std::fs::write(&source, sound::tone(6000.0, 40)).expect("source");
    let first = spectrum.levels(&source, 0).expect("début");
    assert_eq!(first.len(), BANDS * RATE * SECONDS);
    assert!(sound::loudest(&first) > 12);
    // Dix secondes avant la fin, l’extrait est plus court ; après, il est vide.
    let last = spectrum.levels(&source, 30_000).expect("fin").len() / BANDS;
    assert!((245..=250).contains(&last), "{last}");
    assert!(spectrum
        .levels(&source, 60_000)
        .unwrap_or_default()
        .is_empty());
    assert!(spectrum.levels(&folder.join("absent.mp3"), 0).is_err());
    assert_eq!(
        std::fs::read_dir(folder.join("spectre"))
            .expect("dossier")
            .count(),
        0
    );
    std::fs::remove_dir_all(folder).expect("nettoyage");
}

#[test]
fn pistes_illisibles_passees_sans_boucle() {
    let (c, _) = player(&["a.bad", "b"], 0);
    assert_eq!(title(&c), "b");
    assert_eq!(c.snapshot().unreadable.as_deref(), Some("a.bad"));
    let (mut c, _) = player(&["a.bad", "b.bad"], 0);
    assert_eq!(c.snapshot().state, State::Stopped);
    c.set_repeat(Repeat::All);
    c.play();
    assert_eq!(c.snapshot().state, State::Stopped);
}

#[test]
fn format_refuse_converti_par_ffmpeg() {
    let Some(program) = std::env::var_os("OMNIVIA_FFMPEG").map(PathBuf::from) else {
        println!("NON VÉRIFIÉ : OMNIVIA_FFMPEG absent");
        return;
    };
    let folder = std::env::temp_dir().join(format!("omnivia-convert-{}", std::process::id()));
    let converter = Converter::new(program, folder.join("lecture")).expect("ffmpeg");
    // Un WAV d’une seconde de silence sous une extension que le faux lecteur refuse.
    let mut wav = b"RIFF\x64\x1f\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\x40\x1f\0\0".to_vec();
    wav.resize(wav.len() + 8000, 0);
    let source = folder.join("été piste.bad");
    std::fs::write(&source, &wav).expect("source");
    let log = Rc::new(RefCell::new(Log::default()));
    let mut controller = Controller::new(Box::new(Fake(Rc::clone(&log))), Some(converter), 1);
    let mut track = track("x");
    track.path = source.clone();
    controller.play_tracks(vec![track], 0, None);
    assert_eq!(controller.snapshot().state, State::Playing);
    assert!(log.borrow().loaded[0].starts_with("lecture-"));
    assert_eq!(std::fs::read(&source).expect("original"), wav);
    std::fs::remove_dir_all(folder).expect("nettoyage");
}

/// Lecture réelle par Windows de chaque fichier de `OMNIVIA_SAMPLES`.
#[cfg(windows)]
#[test]
fn lecture_reelle_des_formats() {
    use std::time::{Duration, Instant};

    let (Some(samples), Some(program)) = (
        std::env::var_os("OMNIVIA_SAMPLES"),
        std::env::var_os("OMNIVIA_FFMPEG"),
    ) else {
        println!("NON VÉRIFIÉ : OMNIVIA_SAMPLES ou OMNIVIA_FFMPEG absent");
        return;
    };
    let cache = std::env::temp_dir().join(format!("omnivia-lecture-{}", std::process::id()));
    let mut files: Vec<PathBuf> = std::fs::read_dir(samples)
        .expect("échantillons")
        .map(|entry| entry.expect("entrée").path())
        .collect();
    files.sort();
    let mut silent = Vec::new();
    for file in files {
        let converter = Converter::new(program.clone().into(), cache.clone()).expect("ffmpeg");
        let backend = system(Box::new(|_| {})).expect("lecteur Windows");
        let mut controller = Controller::new(backend, Some(converter), 1);
        controller.set_volume(0.05);
        let name = file
            .file_name()
            .expect("nom")
            .to_string_lossy()
            .into_owned();
        let mut track = track(&name);
        track.path = file;
        let start = Instant::now();
        controller.play_tracks(vec![track], 0, None);
        while controller.snapshot().position_ms < 300 && start.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(50));
            controller.tick();
        }
        let now = controller.snapshot();
        let how = if now.position_ms < 300 {
            silent.push(name.clone());
            "ILLISIBLE"
        } else if controller.converted() {
            "par FFmpeg"
        } else {
            "direct"
        };
        println!("{name} : {how}, durée {} ms", now.duration_ms);
        controller.stop();
    }
    let _ = std::fs::remove_dir_all(cache);
    assert!(silent.is_empty(), "formats non lus : {silent:?}");
}
