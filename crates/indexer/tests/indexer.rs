//! Le moteur face à de vrais dossiers, créés puis supprimés par chaque essai.
//! Les mêmes essais tournent sous Windows et sous Linux.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use omnivia_core::exclusion::ExclusionKind;
use omnivia_indexer::{Engine, Indexer, Phase, Report, Scope};
use omnivia_store::{Store, Summary};

/// Dossier jetable : `media/` est l’emplacement analysé, la base est à côté.
struct Lab {
    base: PathBuf,
    engine: Engine,
}

impl Lab {
    fn new(name: &str) -> Self {
        let base = std::env::temp_dir().join(format!("omnivia-idx-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("media")).expect("dossier d’essai");
        fs::create_dir_all(base.join("data")).expect("dossier de la base");
        let store = Store::open(&base.join("data/omnivia.sqlite")).expect("base");
        store
            .add_custom_root(&base.join("media"))
            .expect("emplacement");
        Self {
            engine: Engine::new(store),
            base,
        }
    }

    fn path(&self, relative: &str) -> PathBuf {
        relative
            .split('/')
            .fold(self.base.join("media"), |path, part| path.join(part))
    }

    fn write(&self, relative: &str, content: &[u8]) {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("dossiers");
        fs::write(path, content).expect("écriture");
    }

    fn rename(&self, from: &str, to: &str) {
        let to = self.path(to);
        fs::create_dir_all(to.parent().expect("parent")).expect("dossiers");
        fs::rename(self.path(from), to).expect("renommage");
    }

    fn store(&self) -> &Store {
        self.engine.store()
    }

    fn inventory(&self) -> Report {
        self.engine
            .inventory(&Scope::All, &AtomicBool::new(false), &AtomicU64::new(0))
            .expect("inventaire")
    }

    fn analyze(&self) {
        let (stop, mut after) = (AtomicBool::new(false), 0);
        while self.engine.analyze(&mut after, 64, &stop).expect("lecture") > 0 {}
    }

    fn scan(&self) -> Report {
        let report = self.inventory();
        self.analyze();
        report
    }

    fn summary(&self) -> Summary {
        self.store().summary().expect("résumé")
    }

    /// Tous les fichiers visibles, sous la forme `dossier/.../nom`, avec leur identifiant.
    fn tree(&self) -> Vec<(String, i64)> {
        let mut found = Vec::new();
        let roots = self.store().album(None, 0, 0).expect("racines").folders;
        let mut queue: Vec<(i64, String)> = roots.iter().map(|f| (f.id, String::new())).collect();
        while let Some((id, prefix)) = queue.pop() {
            let album = self.store().album(Some(id), 0, 1_000_000).expect("album");
            found.extend(
                album
                    .files
                    .iter()
                    .map(|f| (format!("{prefix}{}", f.name), f.id)),
            );
            queue.extend(
                album
                    .folders
                    .iter()
                    .map(|f| (f.id, format!("{prefix}{}/", f.name))),
            );
        }
        found.sort();
        found
    }

    fn names(&self) -> Vec<String> {
        self.tree().into_iter().map(|(name, _)| name).collect()
    }

    fn id_of(&self, name: &str) -> i64 {
        self.tree()
            .into_iter()
            .find(|(n, _)| n == name)
            .map_or_else(|| panic!("absent : {name}"), |(_, id)| id)
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn disk_listing(dir: &Path) -> Vec<PathBuf> {
    let mut all = Vec::new();
    for entry in fs::read_dir(dir).expect("lecture").flatten() {
        if entry.path().is_dir() {
            all.extend(disk_listing(&entry.path()));
        }
        all.push(entry.path());
    }
    all.sort();
    all
}

#[test]
fn les_dossiers_physiques_sont_les_albums() {
    let lab = Lab::new("arbre");
    lab.write("2025/Septembre 2025/rentrée 📷.jpg", b"a");
    lab.write("2025/Août 2025/plage.png", b"b");
    lab.write("2025/Août 2025/notes.txt", b"texte");
    lab.write("2025/Vide/readme.md", b"texte");
    lab.write("morceau.mp3", b"c");
    let before = disk_listing(&lab.base.join("media"));

    let report = lab.scan();

    assert_eq!(report.added, 3);
    assert_eq!(
        lab.names(),
        [
            "2025/Août 2025/plage.png",
            "2025/Septembre 2025/rentrée 📷.jpg",
            "morceau.mp3",
        ]
    );
    let summary = lab.summary();
    assert_eq!((summary.images, summary.videos, summary.audios), (2, 0, 1));
    assert_eq!((summary.pending, summary.errors), (0, 0));
    // Aucun déplacement, aucune réorganisation.
    assert_eq!(disk_listing(&lab.base.join("media")), before);
    // Une seconde analyse ne change rien et ne relit rien.
    let again = lab.inventory();
    assert!(!again.changed(), "{again:?}");
    assert_eq!(lab.summary().pending, 0);
}

#[test]
fn exclusions_imbriquees_et_de_tous_types() {
    let lab = Lab::new("exclusions");
    lab.write("Preuve/secret.jpg", b"1");
    lab.write("Preuve/Sous/autre.jpg", b"2");
    lab.write("Preuves/visible.jpg", b"3");
    lab.write("cache-vignettes/v.jpg", b"4");
    lab.write("brouillon.gif", b"5");
    lab.write("garde.jpg", b"6");
    let store = lab.store();
    // Déjà en place avant la première analyse : jamais indexé.
    store
        .add_folder_exclusion(&lab.path("Preuve"))
        .expect("dossier");
    store
        .add_folder_exclusion(&lab.path("Preuve/Sous"))
        .expect("imbriquée");
    assert!(store.add_folder_exclusion(&lab.path("Preuve")).is_err());
    store
        .add_pattern_exclusion(ExclusionKind::Name, "cache*")
        .expect("motif");
    store
        .add_pattern_exclusion(ExclusionKind::Extension, "gif")
        .expect("extension");

    lab.scan();
    assert_eq!(lab.names(), ["Preuves/visible.jpg", "garde.jpg"]);
    assert_eq!(lab.summary().images, 2);

    // Retirer l’exclusion parente ne lève pas celle du sous-dossier.
    let parent = lab.path("Preuve").to_string_lossy().into_owned();
    let id = store
        .exclusions()
        .expect("liste")
        .into_iter()
        .find(|e| e.value == parent)
        .expect("présente")
        .id;
    store.remove_exclusion(id).expect("retrait");
    lab.scan();
    assert_eq!(
        lab.names(),
        ["Preuve/secret.jpg", "Preuves/visible.jpg", "garde.jpg"]
    );

    // Ajoutée après coup : retirée de l’index, pas comptée, fichiers intacts.
    store
        .add_folder_exclusion(&lab.path("Preuves"))
        .expect("dossier");
    store
        .add_pattern_exclusion(ExclusionKind::Name, "garde.*")
        .expect("motif");
    lab.scan();
    assert_eq!(lab.names(), ["Preuve/secret.jpg"]);
    let summary = lab.summary();
    assert_eq!((summary.images, summary.missing), (1, 0));
    assert!(lab.path("Preuves/visible.jpg").is_file());
}

#[test]
fn un_emplacement_entierement_exclu_reste_vide() {
    let lab = Lab::new("racine-exclue");
    lab.write("a.jpg", b"a");
    lab.scan();
    lab.store()
        .add_folder_exclusion(&lab.base.join("media"))
        .expect("exclusion");
    lab.scan();
    assert!(lab.names().is_empty());
    assert_eq!(lab.summary(), Summary::default());
}

#[test]
fn les_changements_faits_hors_d_omnivia_sont_suivis() {
    let lab = Lab::new("changements");
    lab.write("a/un.jpg", b"contenu un");
    lab.write("a/deux.jpg", b"contenu deux");
    lab.write("b/trois.jpg", b"contenu trois");
    lab.write("vieux/quatre.jpg", b"contenu quatre");
    lab.scan();
    let (un, deux, quatre) = (
        lab.id_of("a/un.jpg"),
        lab.id_of("a/deux.jpg"),
        lab.id_of("vieux/quatre.jpg"),
    );

    lab.rename("a/un.jpg", "a/renommé.jpg");
    lab.rename("a/deux.jpg", "b/deux.jpg");
    lab.rename("vieux", "neuf");
    lab.write("b/trois.jpg", b"contenu trois, puis retouche");
    lab.write("b/nouveau.jpg", b"contenu neuf");
    let report = lab.scan();

    assert_eq!((report.moved, report.updated), (3, 1), "{report:?}");
    // La même entrée suit le fichier : les futurs favoris et couvertures aussi.
    assert_eq!(lab.id_of("a/renommé.jpg"), un);
    assert_eq!(lab.id_of("b/deux.jpg"), deux);
    assert_eq!(lab.id_of("neuf/quatre.jpg"), quatre);
    assert_eq!(
        lab.names(),
        [
            "a/renommé.jpg",
            "b/deux.jpg",
            "b/nouveau.jpg",
            "b/trois.jpg",
            "neuf/quatre.jpg",
        ]
    );
    assert_eq!(lab.summary().missing, 0);

    // Suppression : masqué tout de suite, oublié à l’analyse complète suivante.
    fs::remove_file(lab.path("b/nouveau.jpg")).expect("suppression");
    fs::remove_dir_all(lab.path("neuf")).expect("suppression");
    lab.scan();
    assert_eq!((lab.summary().images, lab.summary().missing), (3, 2));
    lab.scan();
    assert_eq!((lab.summary().images, lab.summary().missing), (3, 0));
}

#[test]
fn un_deplacement_par_copie_est_reconnu_par_le_contenu() {
    let lab = Lab::new("copie");
    lab.write("a/film.mp4", b"des octets de film");
    lab.scan();
    let id = lab.id_of("a/film.mp4");
    // Comme entre deux disques : nouveau fichier, puis suppression de l’ancien.
    lab.write("b/film.mp4", b"des octets de film");
    fs::remove_file(lab.path("a/film.mp4")).expect("suppression");
    lab.scan();
    assert_eq!(lab.names(), ["b/film.mp4"]);
    assert_eq!(lab.id_of("b/film.mp4"), id);
}

#[test]
fn les_copies_identiques_sont_des_doublons() {
    let lab = Lab::new("doublons");
    lab.write("a/x.jpg", b"identique");
    lab.write("b/autre nom.jpg", b"identique");
    lab.write("b/different.jpg", b"different");
    lab.scan();
    assert_eq!(lab.summary().duplicates, 1);
    assert_eq!(lab.summary().images, 3);
}

#[test]
fn un_emplacement_indisponible_ne_perd_rien() {
    let lab = Lab::new("debranche");
    lab.write("a/un.jpg", b"1");
    lab.scan();
    let id = lab.id_of("a/un.jpg");
    fs::rename(lab.base.join("media"), lab.base.join("debranche")).expect("retrait");
    for _ in 0..3 {
        let report = lab.scan();
        assert_eq!((report.unavailable.len(), report.gone), (1, 0));
    }
    assert_eq!(lab.summary().images, 1);
    fs::rename(lab.base.join("debranche"), lab.base.join("media")).expect("retour");
    lab.scan();
    assert_eq!(lab.id_of("a/un.jpg"), id);
}

/// Retire ou rend le droit de lire un dossier.
fn deny(path: &Path, deny: bool) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = if deny { 0o000 } else { 0o755 };
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("droits");
    }
    #[cfg(windows)]
    {
        let user = std::env::var("USERNAME").expect("utilisateur");
        let mut command = std::process::Command::new("icacls");
        command.arg(path);
        if deny {
            command.args(["/deny", &format!("{user}:(RD)")]);
        } else {
            command.args(["/remove:d", &user]);
        }
        assert!(command.output().expect("icacls").status.success());
    }
}

#[test]
fn un_acces_refuse_conserve_ce_qui_etait_connu() {
    let lab = Lab::new("refus");
    lab.write("prive/un.jpg", b"1");
    lab.write("public/deux.jpg", b"2");
    lab.scan();
    let dir = lab.path("prive");
    deny(&dir, true);
    if fs::read_dir(&dir).is_ok() {
        deny(&dir, false);
        println!("NON VÉRIFIÉ : ce compte lit le dossier malgré le refus (administrateur ?)");
        return;
    }
    let report = lab.scan();
    let summary = lab.summary();
    deny(&dir, false);
    assert_eq!(report.gone, 0);
    assert_eq!((summary.images, summary.denied_folders), (2, 1));
    assert!(lab
        .store()
        .problems(10)
        .expect("problèmes")
        .iter()
        .any(|p| p.code == "denied"));
    lab.scan();
    assert_eq!(lab.summary().denied_folders, 0);
}

#[test]
fn une_analyse_annulee_reprend_sans_rien_oublier() {
    let lab = Lab::new("annulation");
    for i in 0..50 {
        lab.write(&format!("d{}/f{i}.jpg", i % 5), format!("n{i}").as_bytes());
    }
    let stopped = lab
        .engine
        .inventory(&Scope::All, &AtomicBool::new(true), &AtomicU64::new(0))
        .expect("inventaire");
    assert!(stopped.cancelled);
    assert_eq!(lab.summary().missing, 0);

    lab.inventory();
    let (stop, mut after) = (AtomicBool::new(false), 0);
    assert_eq!(lab.engine.analyze(&mut after, 20, &stop).expect("lot"), 20);
    stop.store(true, Ordering::Relaxed);
    assert_eq!(lab.engine.analyze(&mut after, 20, &stop).expect("arrêt"), 0);
    assert_eq!(lab.summary().pending, 30);
    // Reprise comme après un redémarrage : seuls les fichiers restants sont lus.
    lab.analyze();
    assert_eq!((lab.summary().pending, lab.summary().images), (0, 50));
}

#[test]
fn les_metadonnees_utiles_sont_lues() {
    let lab = Lab::new("metadonnees");
    // En-tête PNG de 640 × 480.
    let mut png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
    png.extend(640_u32.to_be_bytes());
    png.extend(480_u32.to_be_bytes());
    png.extend([8, 2, 0, 0, 0, 0, 0, 0, 0]);
    lab.write("image.png", &png);
    // Une seconde de silence : 8000 échantillons de 8 bits.
    let mut wav = b"RIFF".to_vec();
    wav.extend(8036_u32.to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend([1, 0, 1, 0]);
    wav.extend(8000_u32.to_le_bytes());
    wav.extend(8000_u32.to_le_bytes());
    wav.extend([1, 0, 8, 0]);
    wav.extend(b"data");
    wav.extend(8000_u32.to_le_bytes());
    wav.extend(vec![128; 8000]);
    lab.write("son.wav", &wav);
    lab.write("abime.jpg", b"ceci n'est pas une image");
    lab.scan();

    let db = rusqlite::Connection::open(lab.base.join("data/omnivia.sqlite")).expect("base");
    let value = |sql: &str| -> Option<i64> { db.query_row(sql, [], |r| r.get(0)).expect(sql) };
    assert_eq!(
        value("SELECT width * 1000 + height FROM contents WHERE media = 'image' AND width > 0"),
        Some(640_480)
    );
    assert_eq!(
        value("SELECT duration_ms FROM contents WHERE media = 'audio'"),
        Some(1000)
    );
    // Un fichier abîmé reste indexé, avec son empreinte.
    assert_eq!(lab.summary().images, 2);
    assert_eq!(lab.summary().pending, 0);
}

/// Attend qu’une condition devienne vraie ; renvoie le temps écoulé.
fn wait_for(what: &str, limit: Duration, mut ready: impl FnMut() -> bool) -> Duration {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < limit, "délai dépassé : {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
    start.elapsed()
}

#[test]
fn la_surveillance_suit_les_changements_en_temps_reel() {
    let lab = Lab::new("veille");
    lab.write("a/un.jpg", b"1");
    let indexer = Indexer::start(&lab.base.join("data/omnivia.sqlite")).expect("démarrage");
    let long = Duration::from_secs(20);
    wait_for("analyse initiale", long, || {
        lab.summary().images == 1 && indexer.status().phase == Phase::Idle
    });

    lab.write("a/deux.jpg", b"2");
    let delay = wait_for("nouveau fichier", long, || lab.summary().images == 2);
    println!("nouveau fichier visible après {delay:?}");
    assert!(delay < Duration::from_secs(5), "{delay:?}");

    lab.write("b/c/trois.jpg", b"3");
    wait_for("nouveaux dossiers", long, || lab.summary().images == 3);

    let id = lab.id_of("a/un.jpg");
    lab.rename("a/un.jpg", "b/un.jpg");
    wait_for("déplacement", long, || {
        lab.names().contains(&"b/un.jpg".into())
    });
    wait_for("même entrée", long, || lab.id_of("b/un.jpg") == id);

    fs::remove_dir_all(lab.path("b")).expect("suppression");
    wait_for("suppression", long, || lab.summary().images == 1);

    // Annulée : plus rien n’est suivi jusqu’à la demande suivante.
    indexer.cancel();
    wait_for("annulation", long, || {
        indexer.status().phase == Phase::Cancelled
    });
    lab.write("apres.jpg", b"4");
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(lab.summary().images, 1);
    indexer.rescan();
    wait_for("reprise", long, || {
        lab.summary().images == 2 && lab.summary().pending == 0
    });

    // Une exclusion ajoutée pendant la surveillance s’applique aussitôt.
    lab.store()
        .add_folder_exclusion(&lab.path("a"))
        .expect("exclusion");
    indexer.reload();
    wait_for("exclusion", long, || lab.summary().images == 1);
    lab.write("a/ignore.jpg", b"5");
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(lab.summary().images, 1);
}

/// Grand volume. `OMNIVIA_VOLUME=100000 cargo test --release volume -- --ignored --nocapture`
#[test]
#[ignore = "long : à lancer à la demande"]
fn volume_de_fichiers() {
    let count: usize = std::env::var("OMNIVIA_VOLUME")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20_000);
    let lab = Lab::new("volume");
    for i in 0..count {
        lab.write(
            &format!("{}/{}/f{i}.jpg", i / 2000, (i / 100) % 20),
            format!("contenu {i}").as_bytes(),
        );
    }
    let time = |label: &str, action: &dyn Fn()| {
        let start = Instant::now();
        action();
        println!("{label} : {:.1?}", start.elapsed());
    };
    println!("{count} fichiers");
    time("inventaire initial", &|| {
        lab.inventory();
    });
    time("lecture des contenus", &|| lab.analyze());
    time("nouvel inventaire sans changement", &|| {
        assert!(!lab.inventory().changed());
    });
    time("résumé", &|| {
        assert_eq!(lab.summary().images, i64::try_from(count).expect("compte"));
    });
    time("liste des albums", &|| {
        lab.store().album(None, 0, 0).expect("albums");
    });
    time("diaporama de tout l’emplacement", &|| {
        let store = lab.store();
        let root = store.album(None, 0, 0).expect("albums").folders[0].id;
        let slides = store
            .slides(root, true, omnivia_store::Order::Name)
            .expect("diaporama");
        assert_eq!(slides.len(), count);
    });
    time("recherche dans tous les fichiers", &|| {
        let found = lab.store().search("jpg", None, 120).expect("recherche");
        assert!(found.total > 0);
    });
}
