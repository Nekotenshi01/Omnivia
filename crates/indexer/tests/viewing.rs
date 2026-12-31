//! Diaporama d’un album et reprise de lecture.

use std::fs;
use std::sync::atomic::{AtomicBool, AtomicU64};

use omnivia_indexer::{Engine, Scope};
use omnivia_store::{Order, Store};

#[test]
fn diaporama_recursif_et_reprise() {
    let base = std::env::temp_dir().join(format!("omnivia-view-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let media = base.join("media");
    let write = |parts: &[&str], content: &str| {
        let path = parts.iter().fold(media.clone(), |p, part| p.join(part));
        fs::create_dir_all(path.parent().expect("parent")).expect("dossiers");
        fs::write(path, content).expect("écriture");
    };
    write(&["2025", "Septembre 2025", "photo10.01.02.2001.jpg"], "a");
    write(&["2025", "Septembre 2025", "photo2.jpg"], "b");
    write(&["2025", "Août 2025", "été.01.02.2030.svg"], "c");
    write(&["2025", "couverture.png"], "d");
    write(&["2025", "film.mp4"], "e");
    fs::create_dir_all(base.join("data")).expect("base");
    let store = Store::open(&base.join("data/omnivia.sqlite")).expect("base");
    store.add_custom_root(&media).expect("emplacement");
    let engine = Engine::new(store);
    let (stop, mut after) = (AtomicBool::new(false), 0);
    engine
        .inventory(&Scope::All, &stop, &AtomicU64::new(0))
        .expect("inventaire");
    while engine.analyze(&mut after, 64, &stop).expect("lecture") > 0 {}
    let store = engine.store();
    let folder = |name: &str| {
        let root = store.album(None, 0, 0).expect("racines").folders[0].id;
        let year = store.album(Some(root), 0, 0).expect("année").folders[0].id;
        if name == "2025" {
            return year;
        }
        let album = store.album(Some(year), 0, 0).expect("mois");
        album
            .folders
            .iter()
            .find(|f| f.name == name)
            .expect("mois")
            .id
    };
    let names = |folder, recursive, order| -> Vec<String> {
        let slides = store.slides(folder, recursive, order).expect("diaporama");
        slides.into_iter().map(|s| s.name).collect()
    };

    // Un sous-album seul : « 2 » avant « 10 ».
    assert_eq!(
        names(folder("Septembre 2025"), true, Order::Name),
        ["photo2.jpg", "photo10.01.02.2001.jpg"]
    );
    // L’album parent : le sien, puis les sous-albums dans l’ordre ; la vidéo n’y est pas.
    assert_eq!(
        names(folder("2025"), true, Order::Name),
        [
            "couverture.png",
            "été.01.02.2030.svg",
            "photo2.jpg",
            "photo10.01.02.2001.jpg"
        ]
    );
    assert_eq!(
        names(folder("2025"), false, Order::Name),
        ["couverture.png"]
    );
    let dated = names(folder("2025"), true, Order::Date);
    assert_eq!(
        dated.first().map(String::as_str),
        Some("photo10.01.02.2001.jpg")
    );
    assert_eq!(dated.last().map(String::as_str), Some("été.01.02.2030.svg"));

    let film = store
        .library(omnivia_core::media::Media::Video, 0, 10)
        .expect("vidéos")
        .items[0]
        .id;
    let resume = |position| {
        store
            .set_position(film, position, 60_000)
            .expect("position");
        store.position(film).expect("reprise")
    };
    assert_eq!(resume(30_000), 30_000);
    assert_eq!(resume(2_000), 0);
    assert_eq!(resume(30_000), 30_000);
    assert_eq!(resume(58_000), 0);
    let _ = fs::remove_dir_all(base);
}

#[test]
fn fichier_retrouve_par_son_chemin() {
    let base = std::env::temp_dir().join(format!("omnivia-chemin-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let media = base.join("media");
    fs::create_dir_all(media.join("Été")).expect("dossiers");
    for (path, content) in [("photo.jpg", "a"), ("Été/photo.jpg", "b")] {
        fs::write(media.join(path), content).expect("écriture");
    }
    let store = Store::open(&base.join("omnivia.sqlite")).expect("base");
    store.add_custom_root(&media).expect("emplacement");
    let inside = media.join("Été").join("photo.jpg");
    assert_eq!(store.find_file(&inside).expect("recherche"), None);
    let engine = Engine::new(store);
    engine
        .inventory(&Scope::All, &AtomicBool::new(false), &AtomicU64::new(0))
        .expect("inventaire");
    let store = engine.store();
    let id = store.find_file(&inside).expect("recherche").expect("connu");
    assert_eq!(store.file(id).expect("fichier").path, inside);
    if cfg!(windows) {
        let shouted = media.join("Été").join("PHOTO.JPG");
        assert_eq!(store.find_file(&shouted).expect("recherche"), Some(id));
    }
    let outside = base.join("photo.jpg");
    assert_eq!(store.find_file(&outside).expect("recherche"), None);
    drop(engine);
    fs::remove_dir_all(&base).expect("nettoyage");
}
