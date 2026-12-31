//! Étape 14 : pochettes choisies, écoutes, et retrait d’Omnivia sans toucher au disque.

use std::fs;
use std::sync::atomic::{AtomicBool, AtomicU64};

use omnivia_core::media::Media;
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
fn pochettes_ecoutes_et_retrait() {
    let base = std::env::temp_dir().join(format!("omnivia-pochettes-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let media = base.join("média");
    fs::create_dir_all(media.join("copies")).expect("dossiers");
    fs::create_dir_all(base.join("data")).expect("base");
    for (name, content) in [
        ("a.mp3", "un"),
        ("b.mp3", "deux"),
        ("copies/a bis.mp3", "un"),
    ] {
        fs::write(media.join(name), content).expect("écriture");
    }
    let store = Store::open(&base.join("data/omnivia.sqlite")).expect("base");
    store.add_custom_root(&media).expect("emplacement");
    let engine = Engine::new(store);
    scan(&engine);
    let store = engine.store();
    let ids = || -> Vec<(String, i64)> {
        let mut items = store.library(Media::Audio, 0, 10).expect("pistes").items;
        items.sort_by(|a, b| a.name.cmp(&b.name));
        items.into_iter().map(|i| (i.name, i.id)).collect()
    };
    let (a, b) = (ids()[0].1, ids()[1].1);

    // La pochette vaut pour le contenu, donc pour ses copies.
    store.set_artwork(a, Some(b"jpeg")).expect("pochette");
    let hash = store.file(a).expect("piste").hash.expect("empreinte");
    assert_eq!(
        store.artwork(&hash).expect("lecture"),
        Some(b"jpeg".to_vec())
    );
    assert_eq!(store.artworks().expect("liste").len(), 2);
    store.mark_played(a).expect("écoute");
    store.mark_played(a).expect("écoute");
    store.set_favorite(b, true).expect("favori");
    let facts = store.facts(&[a, b]).expect("écoutes");
    assert_eq!((facts[0].plays, facts[0].favorite), (2, false));
    assert_eq!((facts[1].plays, facts[1].favorite), (0, true));

    // Des étiquettes réécrites changent le contenu : tout suit.
    fs::write(media.join("a.mp3"), "un, retouché").expect("écriture");
    scan(&engine);
    assert_eq!(store.facts(&[a]).expect("écoutes")[0].plays, 2);
    assert!(store.artworks().expect("liste").contains_key(&a));
    store.set_artwork(a, None).expect("retrait");
    assert!(!store.artworks().expect("liste").contains_key(&a));

    let list = store.create_playlist("Route").expect("playlist");
    store
        .set_playlist_cover(list, Some(b"image"))
        .expect("pochette");
    assert!(store.playlists().expect("liste")[0].cover.is_some());
    store.set_playlist_cover(list, None).expect("retrait");
    assert_eq!(store.playlists().expect("liste")[0].cover, None);

    // Retirée d’Omnivia : absente même après une analyse, présente sur le disque.
    store.hide(b).expect("retrait");
    scan(&engine);
    assert!(ids().iter().all(|(name, _)| name != "b.mp3"));
    assert!(media.join("b.mp3").exists());
    let exclusion = store.exclusions().expect("exclusions").remove(0);
    assert!(exclusion.value.ends_with("b.mp3"));
    store.remove_exclusion(exclusion.id).expect("remise");
    scan(&engine);
    assert!(ids().iter().any(|(name, _)| name == "b.mp3"));
    let _ = fs::remove_dir_all(base);
}
