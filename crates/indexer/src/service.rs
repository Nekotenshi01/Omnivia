//! Fil d’arrière-plan : analyse initiale, surveillance, annulation et reprise.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use omnivia_core::location::{is_within, path_key};
use omnivia_core::matcher::Matcher;
use omnivia_core::media::Media;
use omnivia_store::Store;
use serde::Serialize;

use crate::engine::{Engine, Scope};
use crate::fsinfo;

/// Calme attendu avant de traiter des changements, et attente maximale.
const QUIET: Duration = Duration::from_millis(1000);
const MAX_WAIT: Duration = Duration::from_secs(4);
/// Contrôle des disques rebranchés ou retirés.
const AVAILABILITY: Duration = Duration::from_secs(15);
/// Analyse de sûreté, pour les partages où la surveillance est peu fiable.
const PERIODIC: Duration = Duration::from_secs(30 * 60);
const ANALYSIS_BATCH: u32 = 8;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    #[default]
    Idle,
    /// Parcours des dossiers.
    Scanning,
    /// Lecture des contenus.
    Analyzing,
    /// Interrompue par l’utilisateur ; reprend à la demande ou au redémarrage.
    Cancelled,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Status {
    pub phase: Phase,
    /// Fichiers multimédias rencontrés par le parcours en cours ou le dernier.
    pub seen: u64,
    /// Augmente quand l’index change : l’interface se rafraîchit alors.
    pub revision: u64,
    /// `database` ou `watch`.
    pub error: Option<&'static str>,
}

enum Message {
    Rescan,
    Cancel,
    Reload,
    Shutdown,
    Files(notify::Result<Event>),
}

#[derive(Default)]
struct Shared {
    status: Mutex<Status>,
    stop: AtomicBool,
    seen: AtomicU64,
}

pub struct Indexer {
    sender: Sender<Message>,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Indexer {
    /// Ouvre sa propre connexion à la base et lance l’analyse initiale.
    pub fn start(database: &Path) -> omnivia_store::Result<Self> {
        let store = Store::open(database)?;
        let (sender, receiver) = channel();
        let shared = Arc::new(Shared::default());
        // La première analyse est déjà due : l’interface ne doit pas dire « à jour ».
        if let Ok(mut status) = shared.status.lock() {
            status.phase = Phase::Scanning;
        }
        let worker = Worker {
            engine: Engine::new(store),
            data_dir: database.parent().map(Path::to_path_buf),
            sender: sender.clone(),
            receiver,
            shared: Arc::clone(&shared),
            watcher: None,
            roots: Vec::new(),
            matcher: Matcher::default(),
            full: true,
            paused: false,
            analyze: false,
            after: 0,
            dirty: BTreeMap::new(),
            first_change: Instant::now(),
            last_change: Instant::now(),
            last_full: Instant::now(),
        };
        let thread = std::thread::Builder::new()
            .name("omnivia-index".into())
            .spawn(move || worker.run())
            .ok();
        Ok(Self {
            sender,
            shared,
            thread,
        })
    }

    #[must_use]
    pub fn status(&self) -> Status {
        let mut status = self
            .shared
            .status
            .lock()
            .map(|status| status.clone())
            .unwrap_or_default();
        status.seen = self.shared.seen.load(Ordering::Relaxed);
        status
    }

    /// Analyse complète, demandée par l’utilisateur.
    pub fn rescan(&self) {
        let _ = self.sender.send(Message::Rescan);
    }

    pub fn cancel(&self) {
        self.interrupt(Message::Cancel);
    }

    /// Les emplacements ou les exclusions ont changé.
    pub fn reload(&self) {
        self.interrupt(Message::Reload);
    }

    fn interrupt(&self, message: Message) {
        // Le drapeau d’abord : le fil ne le baisse qu’en lisant le message.
        self.shared.stop.store(true, Ordering::SeqCst);
        let _ = self.sender.send(message);
    }
}

impl Drop for Indexer {
    fn drop(&mut self) {
        self.interrupt(Message::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Worker {
    engine: Engine,
    /// Les écritures de la base ne doivent pas relancer l’analyse.
    data_dir: Option<PathBuf>,
    sender: Sender<Message>,
    receiver: Receiver<Message>,
    shared: Arc<Shared>,
    watcher: Option<RecommendedWatcher>,
    /// Emplacements activés et accessibles.
    roots: Vec<(i64, PathBuf)>,
    matcher: Matcher,
    full: bool,
    paused: bool,
    analyze: bool,
    after: i64,
    dirty: BTreeMap<PathBuf, bool>,
    first_change: Instant,
    last_change: Instant,
    last_full: Instant,
}

impl Worker {
    fn run(mut self) {
        fsinfo::lower_priority();
        loop {
            while let Ok(message) = self.receiver.try_recv() {
                if !self.handle(message) {
                    return;
                }
            }
            if !self.paused && self.full {
                self.full = false;
                self.dirty.clear();
                self.watch();
                self.inventory(Scope::All);
                self.last_full = Instant::now();
            } else if !self.paused && self.changes_ready() {
                let dirs = std::mem::take(&mut self.dirty);
                self.inventory(Scope::Dirs(dirs));
            } else if !self.paused && self.analyze {
                self.analyze_batch();
            } else {
                let wait = if self.dirty.is_empty() {
                    AVAILABILITY
                } else {
                    Duration::from_millis(100)
                };
                match self.receiver.recv_timeout(wait) {
                    Ok(message) => {
                        if !self.handle(message) {
                            return;
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => self.check_locations(),
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        }
    }

    fn handle(&mut self, message: Message) -> bool {
        match message {
            Message::Shutdown => return false,
            Message::Rescan => {
                self.paused = false;
                self.full = true;
            }
            Message::Cancel => {
                self.shared.stop.store(false, Ordering::SeqCst);
                self.paused = true;
                self.full = false;
                self.analyze = false;
                self.dirty.clear();
                self.set_phase(Phase::Cancelled);
            }
            Message::Reload => {
                self.shared.stop.store(false, Ordering::SeqCst);
                self.paused = false;
                self.full = true;
                self.bump();
            }
            Message::Files(Ok(event)) => self.record(&event),
            // Des événements ont pu être perdus : tout vérifier.
            Message::Files(Err(_)) => self.full = true,
        }
        true
    }

    fn record(&mut self, event: &Event) {
        if event.need_rescan() {
            self.full = true;
            return;
        }
        if self.paused || matches!(event.kind, EventKind::Access(_)) {
            return;
        }
        let renamed = matches!(
            event.kind,
            EventKind::Modify(notify::event::ModifyKind::Name(_))
        );
        for path in &event.paths {
            if self.ignored(path) {
                continue;
            }
            if self.dirty.is_empty() {
                self.first_change = Instant::now();
            }
            self.last_change = Instant::now();
            if let Some(parent) = path.parent() {
                self.dirty.entry(parent.to_path_buf()).or_insert(false);
            }
            if path.is_dir() {
                *self.dirty.entry(path.clone()).or_insert(false) |= renamed;
            }
        }
    }

    fn ignored(&self, path: &Path) -> bool {
        let text = path.to_string_lossy();
        let key = path_key(&text, cfg!(windows));
        let in_data = self.data_dir.as_ref().is_some_and(|dir| {
            let dir = path_key(&dir.to_string_lossy(), cfg!(windows));
            key == dir || is_within(&key, &dir)
        });
        // Un fichier qui n’est pas un média ne change rien à l’index.
        let other_file = path.is_file()
            && path
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .and_then(|e| Media::from_extension(&e))
                .is_none();
        in_data || other_file || self.matcher.excludes_path(&text)
    }

    fn changes_ready(&self) -> bool {
        !self.dirty.is_empty()
            && (self.last_change.elapsed() >= QUIET || self.first_change.elapsed() >= MAX_WAIT)
    }

    /// Emplacements activés et présents, tels que la base les donne.
    fn available_roots(&self) -> Vec<(i64, PathBuf)> {
        let mut roots = self.engine.store().enabled_roots().unwrap_or_default();
        roots.retain(|(_, path)| path.is_dir());
        roots
    }

    /// Surveille les emplacements accessibles.
    fn watch(&mut self) {
        self.matcher = self.engine.store().matcher().unwrap_or_default();
        self.roots = self.available_roots();
        self.watcher = None;
        let sender = self.sender.clone();
        let watcher = notify::recommended_watcher(move |event| {
            let _ = sender.send(Message::Files(event));
        });
        let mut failed = watcher.is_err();
        if let Ok(mut watcher) = watcher {
            for (_, path) in &self.roots {
                failed |= watcher.watch(path, RecursiveMode::Recursive).is_err();
            }
            self.watcher = Some(watcher);
        }
        self.set_error(failed.then_some("watch"));
    }

    fn check_locations(&mut self) {
        if !self.paused
            && (self.available_roots() != self.roots || self.last_full.elapsed() >= PERIODIC)
        {
            self.full = true;
            self.bump();
        }
    }

    fn inventory(&mut self, scope: Scope) {
        self.shared.seen.store(0, Ordering::Relaxed);
        self.set_phase(Phase::Scanning);
        match self
            .engine
            .inventory(&scope, &self.shared.stop, &self.shared.seen)
        {
            Ok(report) => {
                if report.changed() {
                    self.bump();
                }
                self.analyze = !report.cancelled;
                self.after = 0;
                // Interrompue : le message qui suit dit s’il faut reprendre.
                if report.cancelled {
                    return;
                }
            }
            Err(_) => {
                self.set_error(Some("database"));
                self.analyze = false;
            }
        }
        if !self.analyze {
            self.set_phase(Phase::Idle);
        }
    }

    fn analyze_batch(&mut self) {
        self.set_phase(Phase::Analyzing);
        match self
            .engine
            .analyze(&mut self.after, ANALYSIS_BATCH, &self.shared.stop)
        {
            Ok(0) => {
                if !self.shared.stop.load(Ordering::SeqCst) {
                    self.analyze = false;
                    self.set_phase(Phase::Idle);
                }
            }
            Ok(_) => self.bump(),
            Err(_) => {
                self.set_error(Some("database"));
                self.analyze = false;
                self.set_phase(Phase::Idle);
            }
        }
    }

    fn update(&self, change: impl FnOnce(&mut Status)) {
        if let Ok(mut status) = self.shared.status.lock() {
            change(&mut status);
        }
    }

    fn set_phase(&self, phase: Phase) {
        self.update(|status| status.phase = phase);
    }

    fn set_error(&self, error: Option<&'static str>) {
        self.update(|status| status.error = error);
    }

    fn bump(&self) {
        self.update(|status| status.revision += 1);
    }
}
