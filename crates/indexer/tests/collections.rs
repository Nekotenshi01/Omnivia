//! Recherche, favoris et fichiers récents sur de vrais fichiers.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};

use omnivia_core::media::Media;
use omnivia_indexer::{ops, Engine, Scope};
use omnivia_store::{Annotation, Entries, Store};

struct Lab {
    base: PathBuf,
    engine: Engine,
}

impl Lab {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let base = std::env::temp_dir().join(format!("omnivia-coll-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        for (path, content) in files {
            let path = path
                .split('/')
                .fold(base.join("media"), |p, part| p.join(part));
            fs::create_dir_all(path.parent().expect("parent")).expect("dossiers");
            fs::write(path, content).expect("écriture");
        }
        fs::create_dir_all(base.join("data")).expect("base");
        let store = Store::open(&base.join("data/omnivia.sqlite")).expect("base");
        store
            .add_custom_root(&base.join("media"))
            .expect("emplacement");
        let lab = Self {
            base,
            engine: Engine::new(store),
        };
        lab.scan();
        lab
    }

    fn scan(&self) {
        let (stop, mut after) = (AtomicBool::new(false), 0);
        self.engine
            .inventory(&Scope::All, &stop, &AtomicU64::new(0))
            .expect("inventaire");
        while self.engine.analyze(&mut after, 64, &stop).expect("lecture") > 0 {}
    }

    fn store(&self) -> &Store {
        self.engine.store()
    }

    fn search(&self, query: &str) -> Entries {
        self.store().search(query, None, 100).expect("recherche")
    }

    fn id(&self, name: &str) -> i64 {
        let found = self.search(name);
        found.items.iter().find(|e| e.name == name).expect(name).id
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn names(entries: &Entries) -> Vec<&str> {
    let mut names: Vec<_> = entries.items.iter().map(|e| e.name.as_str()).collect();
    names.sort_unstable();
    names
}

const FILES: &[(&str, &str)] = &[
    ("Vacances d’été/Plage.14.08.2019.jpg", "a"),
    ("Vacances d’été/film.mp4", "b"),
    ("Maison/chat.jpg", "c"),
    ("Maison/copie de la plage.jpg", "a"),
    ("Maison/chanson.mp3", "d"),
];

#[test]
fn la_recherche_couvre_noms_albums_dates_et_saisies() {
    let lab = Lab::new("recherche", FILES);
    // Accents, casse et apostrophe indifférents ; l’album compte pour ses fichiers.
    let found = lab.search("VACANCES D'ETE");
    assert_eq!(names(&found), ["Plage.14.08.2019.jpg", "film.mp4"]);
    assert_eq!(found.albums.len(), 1);
    assert_eq!(
        (found.albums[0].name.as_str(), found.albums[0].count),
        ("Vacances d’été", 2)
    );
    // Deux copies, un seul résultat ; tous les mots doivent y être.
    assert_eq!(lab.search("plage").total, 1);
    assert_eq!(names(&lab.search("chat maison")), ["chat.jpg"]);
    assert_eq!(lab.search("chat vacances").total, 0);
    for date in ["14/08/2019", "août 2019", "2019-08"] {
        assert_eq!(lab.search(date).total, 1, "{date}");
    }
    let annotation = Annotation {
        description: Some("Endormi près du poêle".into()),
        ..Annotation::default()
    };
    lab.store()
        .set_annotation(lab.id("chat.jpg"), &annotation)
        .expect("saisie");
    assert_eq!(names(&lab.search("poele")), ["chat.jpg"]);
    // Filtre par type : ni autre média, ni album.
    let audio = lab
        .store()
        .search("maison", Some(Media::Audio), 100)
        .expect("musique");
    assert_eq!(names(&audio), ["chanson.mp3"]);
    assert!(audio.albums.is_empty());
    // Le chemin de l’emplacement ne répond pas à tout.
    assert_eq!(lab.search("omnivia-coll").total, 0);
    assert_eq!(lab.search("  ").total, 0);
    assert_eq!(lab.search("% _ ' \" *").total, 0);
    let one = lab.store().search("a", None, 1).expect("limite");
    assert!(one.items.len() == 1 && one.total > 1);
}

#[test]
fn un_favori_vaut_pour_ses_copies_et_suit_le_fichier() {
    let lab = Lab::new("favoris", FILES);
    let store = lab.store();
    let copy = {
        let album = lab.search("maison").albums[0].id;
        let files = store.album(Some(album), 0, 10).expect("album").files;
        files
            .iter()
            .find(|f| f.name.starts_with("copie"))
            .expect("copie")
            .id
    };
    let plage = lab.search("14/08/2019").items[0].id;
    let chat = lab.id("chat.jpg");
    store.set_favorite(copy, true).expect("marque");
    store.set_favorite(copy, true).expect("sans effet");
    store.set_favorite(chat, true).expect("marque");
    assert!(store.is_favorite(plage).expect("copie") && store.is_favorite(copy).expect("copie"));
    assert_eq!(store.favorites(None, 10).expect("favoris").total, 2);
    assert_eq!(
        store
            .favorites(Some(Media::Video), 10)
            .expect("favoris")
            .total,
        0
    );
    // Renommé dans Omnivia, puis déplacé hors d’Omnivia : toujours favori.
    ops::rename(store, chat, "minou.jpg").expect("renommage");
    let media = lab.base.join("media");
    fs::rename(
        media.join("Maison/minou.jpg"),
        media.join("Vacances d’été/minou.jpg"),
    )
    .expect("déplacement");
    lab.scan();
    let favorites = store.favorites(None, 10).expect("favoris");
    assert!(names(&favorites).contains(&"minou.jpg"), "{favorites:?}");
    assert!(favorites.items.iter().all(|e| e.favorite));
    // Retirer depuis une copie retire pour toutes.
    store.set_favorite(plage, false).expect("retrait");
    assert!(!store.is_favorite(copy).expect("copie"));
    assert_eq!(store.favorites(None, 10).expect("favoris").total, 1);
    assert!(store.set_favorite(999_999, true).is_err());
}

#[test]
fn les_recents_sont_dates_bornes_et_oubliables() {
    let lab = Lab::new("recents", FILES);
    let store = lab.store();
    let (chat, film) = (lab.id("chat.jpg"), lab.id("film.mp4"));
    store.mark_opened(chat).expect("ouverture");
    store.mark_opened(film).expect("ouverture");
    let raw = rusqlite::Connection::open(lab.base.join("data/omnivia.sqlite")).expect("base");
    raw.execute(
        "UPDATE recents SET opened_at = opened_at - 3 * 86400 WHERE file_id = ?1",
        [chat],
    )
    .expect("trois jours plus tôt");
    let recents = store.recents(None).expect("récents");
    let list: Vec<_> = recents.items.iter().map(|e| (e.id, e.days)).collect();
    assert_eq!(list[0], (film, Some(0)));
    assert!(list[1].0 == chat && matches!(list[1].1, Some(2..=4)));
    // Rouvert : il repasse en tête, sans doublon.
    store.mark_opened(chat).expect("ouverture");
    let recents = store.recents(None).expect("récents");
    assert_eq!(recents.total, 2);
    assert!(recents.items.iter().all(|e| e.days == Some(0)));
    assert_eq!(store.recents(Some(Media::Image)).expect("images").total, 1);
    store.clear_recents().expect("oubli");
    assert_eq!(store.recents(None).expect("récents").total, 0);
    assert!(lab.base.join("media/Maison/chat.jpg").exists());
}

#[test]
fn deux_cents_recents_au_plus() {
    let names: Vec<String> = (0..205).map(|i| format!("lot/{i:03}.jpg")).collect();
    let files: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), n.as_str())).collect();
    let lab = Lab::new("bornes", &files);
    for entry in lab.store().search("lot", None, 1000).expect("tous").items {
        lab.store().mark_opened(entry.id).expect("ouverture");
    }
    assert_eq!(lab.store().recents(None).expect("récents").total, 200);
}
