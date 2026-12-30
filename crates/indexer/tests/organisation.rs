//! Bibliothèque, doublons, couvertures, dates, saisies et actions sur fichiers.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64};

use omnivia_core::media::Media;
use omnivia_core::settings::{DatePriority, Settings};
use omnivia_indexer::{ops, Engine, Scope};
use omnivia_media::Fields;
use omnivia_store::{Annotation, Decision, Item, Store};

struct Lab {
    base: PathBuf,
    engine: Engine,
    trashed: RefCell<Vec<PathBuf>>,
}

impl Lab {
    fn new(name: &str) -> Self {
        let base = std::env::temp_dir().join(format!("omnivia-org-{}-{name}", std::process::id()));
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
            trashed: RefCell::default(),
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

    fn image(&self, relative: &str, shade: u8) {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("dossiers");
        image::RgbImage::from_pixel(8, 8, [shade, 0, 0].into())
            .save(path)
            .expect("image");
    }

    fn store(&self) -> &Store {
        self.engine.store()
    }

    fn scan(&self) {
        let (stop, mut after) = (AtomicBool::new(false), 0);
        self.engine
            .inventory(&Scope::All, &stop, &AtomicU64::new(0))
            .expect("inventaire");
        while self.engine.analyze(&mut after, 64, &stop).expect("lecture") > 0 {}
    }

    fn images(&self) -> Vec<Item> {
        self.store()
            .library(Media::Image, 0, 1000)
            .expect("bibliothèque")
            .items
    }

    fn id(&self, name: &str) -> i64 {
        self.images()
            .into_iter()
            .find(|i| i.name == name)
            .map(|i| i.id)
            .unwrap_or_else(|| panic!("absent : {name}"))
    }

    /// Corbeille d’essai : le fichier est supprimé et noté.
    fn trash(&self) -> impl Fn(&Path) -> Result<(), String> + '_ {
        |path| {
            fs::remove_file(path).map_err(|e| e.to_string())?;
            self.trashed.borrow_mut().push(path.to_path_buf());
            Ok(())
        }
    }

    /// Dossier affiché, désigné par son chemin de noms sous l’emplacement.
    fn folder(&self, names: &[&str]) -> i64 {
        let mut id = self.store().album(None, 0, 0).expect("racines").folders[0].id;
        for name in names {
            id = self
                .store()
                .album(Some(id), 0, 0)
                .expect("album")
                .folders
                .iter()
                .find(|f| f.name == *name)
                .unwrap_or_else(|| panic!("dossier {name}"))
                .id;
        }
        id
    }

    fn cover(&self, parent: &[&str], name: &str) -> Option<i64> {
        let parent = self.folder(parent);
        let album = self.store().album(Some(parent), 0, 0).expect("album");
        let folder = album.folders.iter().find(|f| f.name == name);
        folder.expect("dossier").cover.map(|c| c.0)
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn un_contenu_une_seule_fois_avec_tous_ses_emplacements() {
    let lab = Lab::new("bibliotheque");
    lab.image("a/image1.png", 10);
    lab.write(
        "b/image1-copie.png",
        &fs::read(lab.path("a/image1.png")).expect("lecture"),
    );
    // Même nom, contenu différent : ce n’est pas une copie.
    lab.image("b/image1.png", 200);
    lab.scan();
    let items = lab.images();
    assert_eq!(items.len(), 2);
    let twice = items.iter().find(|i| i.copies == 2).expect("groupe");
    // Quel que soit l’emplacement affiché (l’ordre de parcours change d’un
    // système à l’autre), l’homonyme est signalé.
    for location in lab.store().detail(twice.id).expect("fiche").locations {
        let detail = lab.store().detail(location.id).expect("fiche");
        assert_eq!(detail.locations.len(), 2);
        assert!(detail.locations.iter().all(|l| !l.same_physical_file));
        assert_eq!(detail.homonyms.len(), 1, "{}", location.path);
    }
}

#[test]
fn la_date_d_un_nom_vaut_pour_toutes_les_copies() {
    let lab = Lab::new("copie-datee");
    lab.image("photo.png", 60);
    lab.scan();
    // Copie d’une image déjà connue, renommée avec une date.
    let bytes = fs::read(lab.path("photo.png")).expect("lecture");
    lab.write("image.15.01.2010.png", &bytes);
    lab.scan();
    let items = lab.images();
    assert_eq!(items.len(), 1);
    // La liste montre le nom qui porte la date.
    assert_eq!(items[0].name, "image.15.01.2010.png");
    assert_eq!(items[0].date, "2010-01-15");
    for location in lab.store().detail(items[0].id).expect("fiche").locations {
        let dates = lab.store().detail(location.id).expect("fiche").dates;
        assert_eq!(
            (dates.source.as_str(), dates.used.as_str()),
            ("filename", "2010-01-15"),
            "{}",
            location.path
        );
    }
}

#[test]
fn les_dates_suivent_la_priorite_choisie() {
    let lab = Lab::new("dates");
    lab.image("image.15.01.2010.png", 1);
    lab.scan();
    let id = lab.id("image.15.01.2010.png");
    let used = |lab: &Lab| {
        let dates = lab.store().detail(id).expect("fiche").dates;
        (dates.source, dates.used)
    };
    assert_eq!(used(&lab), ("filename".into(), "2010-01-15".into()));

    // Option désactivée : la date du nom n’est plus proposée.
    let off = Settings {
        date_from_name: false,
        ..Settings::default()
    };
    lab.store().save_settings(off).expect("réglage");
    assert_eq!(used(&lab).0, "modified");
    lab.store()
        .save_settings(Settings::default())
        .expect("réglage");

    // Une date écrite dans le fichier passe avant celle du nom, sauf réglage inverse.
    let changes = Fields {
        date: Some("2001-02-03 04:05:06".into()),
        ..Fields::default()
    };
    ops::write_metadata(
        lab.store(),
        id,
        &changes,
        &lab.base.join("data/sauvegardes"),
    )
    .expect("écriture");
    assert_eq!(
        used(&lab),
        ("embedded".into(), "2001-02-03 04:05:06".into())
    );
    let filename_first = Settings {
        date_priority: DatePriority::Filename,
        ..Settings::default()
    };
    lab.store().save_settings(filename_first).expect("réglage");
    assert_eq!(used(&lab).0, "filename");

    // La saisie de l’utilisateur passe avant tout, sans toucher au fichier.
    let bytes = fs::read(lab.path("image.15.01.2010.png")).expect("lecture");
    let annotation = Annotation {
        date: Some("1999-12-31".into()),
        ..Annotation::default()
    };
    lab.store().set_annotation(id, &annotation).expect("saisie");
    assert_eq!(used(&lab), ("user".into(), "1999-12-31".into()));
    assert_eq!(
        fs::read(lab.path("image.15.01.2010.png")).expect("lecture"),
        bytes
    );
    let wrong = Annotation {
        date: Some("31/31".into()),
        ..Annotation::default()
    };
    assert!(lab.store().set_annotation(id, &wrong).is_err());
}

#[test]
fn les_saisies_suivent_le_contenu_et_le_fichier() {
    let lab = Lab::new("saisies");
    lab.image("a/photo.png", 5);
    lab.scan();
    let id = lab.id("photo.png");
    let annotation = Annotation {
        title: Some("Mon titre".into()),
        comment: Some("Gardé".into()),
        ..Annotation::default()
    };
    lab.store().set_annotation(id, &annotation).expect("saisie");

    // Écrire dans le fichier change son contenu : la saisie reste.
    let changes = Fields {
        author: Some("Zoé".into()),
        ..Fields::default()
    };
    let written = ops::write_metadata(
        lab.store(),
        id,
        &changes,
        &lab.base.join("data/sauvegardes"),
    )
    .expect("écriture");
    assert!(written.backup.is_file());
    assert_eq!(
        lab.store().detail(id).expect("fiche").annotation,
        annotation
    );

    // Modifié par un autre logiciel, puis renommé : la saisie reste.
    lab.image("a/photo.png", 90);
    lab.scan();
    assert_eq!(
        lab.store().detail(id).expect("fiche").annotation,
        annotation
    );
    ops::rename(lab.store(), id, "renommée.png").expect("renommage");
    lab.scan();
    assert_eq!(lab.id("renommée.png"), id);
    assert_eq!(
        lab.store().detail(id).expect("fiche").annotation,
        annotation
    );
}

#[test]
fn renommer_n_ecrase_jamais() {
    let lab = Lab::new("renommage");
    lab.image("un.png", 1);
    lab.image("deux.png", 2);
    lab.scan();
    let id = lab.id("un.png");
    let code = |name: &str| ops::rename(lab.store(), id, name).map_err(|e| e.code());
    assert_eq!(code("deux.png"), Err("name_taken"));
    assert_eq!(code("un.jpg"), Err("extension_change"));
    assert_eq!(code("a:b.png"), Err("bad_name"));
    assert_eq!(code("con.png"), Err("bad_name"));
    assert_eq!(code("Un.png"), Ok(()));
    assert!(lab.path("deux.png").is_file());
    // Fichier modifié depuis l’analyse : rien n’est fait.
    lab.write("Un.png", b"autre chose, plus long que le reste");
    assert_eq!(code("trois.png"), Err("changed"));
}

#[test]
fn les_doublons_attendent_une_decision() {
    let lab = Lab::new("decisions");
    lab.image("a/image1.png", 7);
    let bytes = fs::read(lab.path("a/image1.png")).expect("lecture");
    lab.write("a/image1-copie.png", &bytes);
    lab.scan();
    let groups = |filter| lab.store().duplicates(filter, 100).expect("doublons");
    assert_eq!(groups(None).len(), 1);
    let id = groups(None)[0].id;
    // Rien n’est décidé ni supprimé d’office.
    assert!(lab.trashed.borrow().is_empty());

    lab.store()
        .set_decision(id, Some(Decision::Kept))
        .expect("conserver");
    assert!(groups(None).is_empty());
    assert_eq!(groups(Some(Decision::Kept)).len(), 1);
    // Une nouvelle copie repose la question.
    lab.write("b/image1.png", &bytes);
    lab.scan();
    assert_eq!(groups(None).len(), 1);

    lab.store()
        .set_decision(id, Some(Decision::Ignored))
        .expect("ignorer");
    lab.write("c/image1.png", &bytes);
    lab.scan();
    assert!(groups(None).is_empty());
    assert_eq!(groups(Some(Decision::Ignored)).len(), 1);
    lab.store().set_decision(id, None).expect("annuler");
    assert_eq!(groups(None).len(), 1);
}

#[test]
fn la_corbeille_garde_toujours_un_exemplaire() {
    let lab = Lab::new("corbeille");
    lab.image("a/x.png", 9);
    let bytes = fs::read(lab.path("a/x.png")).expect("lecture");
    lab.write("b/x.png", &bytes);
    lab.write("c/x.png", &bytes);
    lab.scan();
    let ids: Vec<i64> = lab
        .store()
        .detail(lab.id("x.png"))
        .expect("fiche")
        .locations
        .iter()
        .map(|l| l.id)
        .collect();
    let trash = lab.trash();
    ops::trash_location(lab.store(), ids[0], &trash).expect("premier");
    // La dernière autre copie a été modifiée entre-temps : refus.
    let last = lab.store().file(ids[2]).expect("fichier").path;
    fs::write(&last, b"contenu remplace par autre chose").expect("modification");
    let refused = ops::trash_location(lab.store(), ids[1], &trash).map_err(|e| e.code());
    assert_eq!(refused, Err("last_copy"));
    assert_eq!(lab.trashed.borrow().len(), 1);

    // Un échec de la Corbeille laisse le fichier et l’index.
    fs::write(&last, &bytes).expect("retour");
    lab.scan();
    let failing = |_: &Path| Err("indisponible".to_owned());
    let result = ops::trash_location(lab.store(), ids[1], &failing).map_err(|e| e.code());
    assert_eq!(result, Err("trash"));
    assert!(lab
        .store()
        .file(ids[1])
        .expect("toujours là")
        .path
        .is_file());

    // Suppression complète : seulement si le nombre montré est toujours exact.
    let wrong = ops::trash_everywhere(lab.store(), ids[1], 5, &trash).map_err(|e| e.code());
    assert_eq!(wrong, Err("changed"));
    assert_eq!(
        ops::trash_everywhere(lab.store(), ids[1], 2, &trash).expect("tout"),
        2
    );
    assert!(lab.images().is_empty());
}

#[test]
fn les_couvertures_sont_automatiques_ou_choisies() {
    let lab = Lab::new("couvertures");
    lab.image("2025/Août/b.png", 1);
    lab.image("2025/Août/a.png", 2);
    lab.image("2025/Septembre/c.png", 3);
    lab.scan();
    // Par défaut : la première image, y compris depuis un sous-album.
    assert_eq!(lab.cover(&["2025"], "Août"), Some(lab.id("a.png")));
    assert_eq!(lab.cover(&[], "2025"), Some(lab.id("a.png")));

    let original = fs::read(lab.path("2025/Août/b.png")).expect("lecture");
    let (august, year) = (lab.folder(&["2025", "Août"]), lab.folder(&["2025"]));
    lab.store()
        .set_cover(august, Some(lab.id("b.png")))
        .expect("choix");
    lab.store()
        .set_cover(year, Some(lab.id("c.png")))
        .expect("choix");
    // Une image d’un autre album n’est pas acceptée.
    assert!(lab
        .store()
        .set_cover(august, Some(lab.id("c.png")))
        .is_err());
    assert_eq!(lab.cover(&["2025"], "Août"), Some(lab.id("b.png")));
    assert_eq!(lab.cover(&[], "2025"), Some(lab.id("c.png")));
    assert_eq!(
        fs::read(lab.path("2025/Août/b.png")).expect("lecture"),
        original
    );

    // Le choix suit le dossier renommé.
    fs::rename(lab.path("2025/Août"), lab.path("2025/Été")).expect("renommage");
    lab.scan();
    assert_eq!(lab.cover(&["2025"], "Été"), Some(lab.id("b.png")));

    // L’image choisie disparaît : retour au choix automatique.
    fs::remove_file(lab.path("2025/Été/b.png")).expect("suppression");
    lab.scan();
    assert_eq!(lab.cover(&["2025"], "Été"), Some(lab.id("a.png")));
    lab.store().set_cover(year, None).expect("automatique");
    assert_eq!(lab.cover(&[], "2025"), Some(lab.id("a.png")));
}

#[test]
fn les_deplacements_n_ecrasent_rien_et_reviennent_a_la_racine() {
    let lab = Lab::new("deplacement");
    lab.image("Ete/plage.png", 1);
    lab.image("Hiver/plage.png", 2);
    lab.scan();
    let store = lab.store();
    let trash = |_: &Path| Err::<(), String>("inutile sur un même disque".into());
    let at = |path: &Path| {
        lab.images()
            .into_iter()
            .map(|i| i.id)
            .find(|id| store.file(*id).expect("fiche").path == path)
            .expect("fichier")
    };
    let summer = at(&lab.path("Ete/plage.png"));
    let winter = store
        .file(at(&lab.path("Hiver/plage.png")))
        .expect("fiche")
        .folder;

    // Conflit : rien ne bouge.
    let refused = ops::move_to(store, summer, winter, None, &trash).expect_err("conflit");
    assert_eq!(refused.code(), "name_taken");
    assert!(lab.path("Ete/plage.png").exists());
    let kind = ops::move_to(store, summer, winter, Some("plage.jpg"), &trash);
    assert_eq!(kind.expect_err("extension").code(), "extension_change");

    ops::move_to(store, summer, winter, Some("plage 2.png"), &trash).expect("déplacement");
    assert!(lab.path("Hiver/plage 2.png").exists() && !lab.path("Ete/plage.png").exists());
    assert_eq!(
        store.file(summer).expect("fiche").path,
        lab.path("Hiver/plage 2.png")
    );

    ops::move_to_root(store, summer, None, &trash).expect("retrait de l’album");
    assert!(lab.path("plage 2.png").exists());
    let again = ops::move_to_root(store, summer, None, &trash).expect_err("déjà à la racine");
    assert_eq!(again.code(), "already_root");
    // Une nouvelle analyse ne trouve ni doublon ni disparition.
    lab.scan();
    assert_eq!(lab.images().len(), 2);
}

#[test]
fn le_changement_de_disque_garde_la_source_en_cas_d_echec() {
    let lab = Lab::new("copie");
    lab.write("a/photo.bin", b"contenu a deplacer");
    fs::create_dir_all(lab.path("b")).expect("dossier");
    let (from, to) = (lab.path("a/photo.bin"), lab.path("b/photo.bin"));
    let hash = blake3::hash(b"contenu a deplacer");
    let empty = || fs::read_dir(lab.path("b")).expect("dossier").count() == 0;

    let refused = |_: &Path| Err::<(), String>("pas de Corbeille".into());
    assert!(ops::copy_then_trash(&from, &to, hash.as_bytes(), &refused).is_err());
    assert!(from.exists() && empty());
    assert!(ops::copy_then_trash(&from, &to, &[0; 32], &refused).is_err());
    assert!(from.exists() && empty());

    let remove = |path: &Path| fs::remove_file(path).map_err(|e| e.to_string());
    ops::copy_then_trash(&from, &to, hash.as_bytes(), &remove).expect("copie vérifiée");
    assert!(!from.exists());
    assert_eq!(fs::read(&to).expect("lecture"), b"contenu a deplacer");
}

#[test]
fn ajout_d_un_fichier_et_suppression_du_seul_exemplaire() {
    let lab = Lab::new("ajout");
    lab.image("Album/a.png", 1);
    let outside = lab.base.join("ailleurs.png");
    fs::copy(lab.path("Album/a.png"), &outside).expect("copie");
    lab.scan();
    let store = lab.store();
    let id = lab.id("a.png");
    let root = store
        .root_folder(store.file(id).expect("fiche").folder)
        .expect("racine");
    let names: Vec<_> = store
        .folders()
        .expect("albums")
        .into_iter()
        .map(|f| (f.depth, f.name))
        .collect();
    assert_eq!(names.len(), 2);
    assert_eq!(names[1], (1, "Album".into()));

    let trash = lab.base.join("corbeille");
    fs::create_dir_all(&trash).expect("corbeille");
    let recycle = |path: &Path| {
        fs::rename(path, trash.join(path.file_name().expect("nom"))).map_err(|e| e.to_string())
    };
    ops::import(store, root, &outside, &recycle).expect("ajout");
    assert!(!outside.exists() && lab.path("ailleurs.png").exists());
    fs::write(&outside, b"texte").expect("fichier");
    assert_eq!(
        ops::import(store, root, &outside, &recycle)
            .expect_err("conflit")
            .code(),
        "name_taken"
    );
    let text = lab.base.join("notes.txt");
    fs::write(&text, b"texte").expect("fichier");
    assert_eq!(
        ops::import(store, root, &text, &recycle)
            .expect_err("format")
            .code(),
        "unsupported"
    );

    ops::trash_file(store, id, &recycle).expect("corbeille");
    assert!(!lab.path("Album/a.png").exists() && trash.join("a.png").exists());
}
