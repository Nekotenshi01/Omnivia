//! Playlists : ordre conservé, pistes retrouvées, fichiers jamais touchés.

use std::fs;
use std::sync::atomic::{AtomicBool, AtomicU64};

use omnivia_core::media::Media;
use omnivia_core::queue::{Repeat, Shuffle};
use omnivia_indexer::{Engine, Scope};
use omnivia_store::Store;

fn scan(engine: &Engine) {
    let (stop, mut after) = (AtomicBool::new(false), 0);
    engine
        .inventory(&Scope::All, &stop, &AtomicU64::new(0))
        .expect("inventaire");
    while engine.analyze(&mut after, 64, &stop).expect("lecture") > 0 {}
}

#[test]
fn les_playlists_gardent_leur_ordre_et_suivent_les_fichiers() {
    let base = std::env::temp_dir().join(format!("omnivia-playlists-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let media = base.join("media");
    fs::create_dir_all(media.join("autre")).expect("dossiers");
    for (name, content) in [("a.mp3", "un"), ("b.mp3", "deux"), ("c.mp3", "trois")] {
        fs::write(media.join(name), content).expect("écriture");
    }
    fs::create_dir_all(base.join("data")).expect("base");
    let store = Store::open(&base.join("data/omnivia.sqlite")).expect("base");
    store.add_custom_root(&media).expect("emplacement");
    let engine = Engine::new(store);
    scan(&engine);

    let (list, ids) = {
        let store = engine.store();
        let mut tracks = store.library(Media::Audio, 0, 10).expect("pistes").items;
        tracks.sort_by(|a, b| a.name.cmp(&b.name));
        let ids: Vec<i64> = tracks.iter().map(|t| t.id).collect();
        let list = store.create_playlist("  Route ").expect("création");
        assert_eq!(
            store.create_playlist("route").expect_err("doublon").code(),
            "playlist_exists"
        );
        assert!(store.create_playlist(" ").is_err());
        store.add_to_playlist(list, &ids).expect("ajout");
        store
            .set_playlist_modes(list, Shuffle::Least, Repeat::All)
            .expect("préférences");
        let items = store.playlist_items(list).expect("pistes");
        store.move_in_playlist(items[2].id, false).expect("monter");
        store.move_in_playlist(items[0].id, false).expect("au bout");
        (list, ids)
    };
    let names = || -> Vec<(String, bool)> {
        let items = engine.store().playlist_items(list).expect("pistes");
        items
            .into_iter()
            .map(|i| (i.name, i.file.is_some()))
            .collect()
    };
    let order =
        |names: Vec<(String, bool)>| -> Vec<String> { names.into_iter().map(|(n, _)| n).collect() };
    assert_eq!(order(names()), ["a.mp3", "c.mp3", "b.mp3"]);

    // Déplacé, puis supprimé, hors d'Omnivia.
    fs::rename(media.join("a.mp3"), media.join("autre/renomme.mp3")).expect("déplacement");
    fs::remove_file(media.join("b.mp3")).expect("suppression");
    scan(&engine);
    assert_eq!(
        names().into_iter().map(|(_, ok)| ok).collect::<Vec<_>>(),
        [true, true, false]
    );
    let store = engine.store();
    let playlists = store.playlists().expect("liste");
    assert_eq!(
        (playlists[0].name.as_str(), playlists[0].count),
        ("Route", 3)
    );
    assert_eq!(
        (playlists[0].shuffle, playlists[0].repeat),
        (Shuffle::Least, Repeat::All)
    );
    let first = store.playlist_items(list).expect("pistes")[0].id;
    store.remove_from_playlist(first).expect("retrait");
    store.rename_playlist(list, "Calme").expect("renommage");
    store.delete_playlist(list).expect("suppression");
    assert!(store.playlists().expect("liste").is_empty());
    assert!(media.join("c.mp3").exists() && ids.len() == 3);
    let _ = fs::remove_dir_all(base);
}
