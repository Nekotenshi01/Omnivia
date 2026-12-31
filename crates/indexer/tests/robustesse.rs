//! Fichiers abîmés ou piégés, emplacement qui disparaît, actions simultanées.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64};

use omnivia_indexer::{ops, Engine, Scope};
use omnivia_store::Store;

fn lab(name: &str) -> (PathBuf, Engine) {
    let base = std::env::temp_dir().join(format!("omnivia-rob-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(base.join("media")).expect("dossier d’essai");
    fs::create_dir_all(base.join("data")).expect("dossier de la base");
    let store = Store::open(&base.join("data/omnivia.sqlite")).expect("base");
    store
        .add_custom_root(&base.join("media"))
        .expect("emplacement");
    (base, Engine::new(store))
}

/// Inventaire puis lecture de tous les contenus.
fn scan(engine: &Engine) {
    let (stop, seen) = (AtomicBool::new(false), AtomicU64::new(0));
    engine
        .inventory(&Scope::All, &stop, &seen)
        .expect("inventaire");
    let mut after = 0;
    while engine.analyze(&mut after, 16, &stop).expect("lecture") > 0 {}
}

/// En-tête PNG annonçant une image gigantesque, sans les pixels.
fn bomb() -> Vec<u8> {
    let mut bytes = vec![137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13];
    let mut header = b"IHDR".to_vec();
    header.extend(100_000u32.to_be_bytes());
    header.extend(100_000u32.to_be_bytes());
    header.extend([8, 6, 0, 0, 0]);
    let mut crc = 0xffff_ffffu32;
    for byte in &header {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (0u32.wrapping_sub(crc & 1)));
        }
    }
    bytes.extend(&header);
    bytes.extend((!crc).to_be_bytes());
    bytes
}

fn id_of(engine: &Engine, name: &str) -> i64 {
    let store = engine.store();
    let folder = store
        .album(None, 0, 10)
        .expect("albums")
        .folders
        .first()
        .expect("racine")
        .id;
    store
        .album(Some(folder), 0, 1000)
        .expect("album")
        .files
        .iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("absent : {name}"))
        .id
}

#[test]
fn les_fichiers_abimes_ou_pieges_ne_font_rien_tomber() {
    let (base, engine) = lab("abimes");
    let media = base.join("media");
    let noise: Vec<u8> = (0..4096u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
        .collect();
    let mut truncated = vec![0xff, 0xd8, 0xff, 0xe1, 0xff, 0xff];
    truncated.extend(b"Exif\0\0II*\0\xff\xff\xff\xff");
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("vide.jpg", Vec::new()),
        ("bruit.jpg", noise.clone()),
        ("bruit.png", noise.clone()),
        ("bruit.gif", noise.clone()),
        ("bruit.tif", noise.clone()),
        ("bruit.mp3", noise.clone()),
        ("bruit.mp4", noise.clone()),
        ("bruit.flac", noise.clone()),
        ("bruit.heic", noise),
        ("tronque.jpg", truncated),
        ("geante.png", bomb()),
    ];
    for (name, content) in &cases {
        fs::write(media.join(name), content).expect("écriture");
    }
    // Ni média ni fichier caché : ignorés.
    fs::write(media.join("notes.txt"), b"texte").expect("écriture");
    scan(&engine);
    assert_eq!(
        engine.store().summary().expect("résumé").images
            + engine.store().summary().expect("résumé").videos
            + engine.store().summary().expect("résumé").audios,
        i64::try_from(cases.len()).expect("nombre")
    );
    let mut thumbnails = Vec::new();
    for (name, content) in &cases {
        let path = media.join(name);
        let _ = omnivia_media::read(&path);
        let _ = omnivia_media::cover(&path, 256);
        let _ = omnivia_media::has_location(&path);
        // Sous Windows, le système peut répondre à notre place : on le note.
        if omnivia_media::thumbnail(&path, 256).is_ok() {
            thumbnails.push(*name);
        }
        assert!(
            omnivia_media::edit::load(&path).is_err(),
            "retouche inattendue : {name}"
        );
        assert_eq!(&fs::read(&path).expect("relecture"), content, "{name}");
    }
    if cfg!(windows) {
        println!("miniatures fournies par Windows : {thumbnails:?}");
    } else {
        assert!(thumbnails.is_empty(), "inattendues : {thumbnails:?}");
    }
    let _ = fs::remove_dir_all(base);
}

#[test]
fn un_disque_retire_puis_rebranche_ne_perd_rien() {
    let (base, engine) = lab("disque");
    fs::write(base.join("media/a.jpg"), b"contenu").expect("écriture");
    scan(&engine);
    let id = id_of(&engine, "a.jpg");
    fs::rename(base.join("media"), base.join("debranche")).expect("retrait");
    scan(&engine);
    // Action demandée pendant l’absence : refus, sans toucher à l’index.
    assert!(ops::rename(engine.store(), id, "b.jpg").is_err());
    assert_eq!(engine.store().summary().expect("résumé").images, 1);
    fs::rename(base.join("debranche"), base.join("media")).expect("retour");
    scan(&engine);
    assert_eq!(id_of(&engine, "a.jpg"), id);
    let _ = fs::remove_dir_all(base);
}

#[test]
fn des_actions_pendant_l_analyse_ne_perdent_aucun_fichier() {
    const FILES: usize = 400;
    let (base, engine) = lab("simultane");
    let media = base.join("media");
    fs::create_dir_all(media.join("cible")).expect("dossier");
    for i in 0..FILES {
        fs::write(media.join(format!("{i:04}.jpg")), format!("contenu {i}")).expect("écriture");
    }
    fs::write(media.join("cible/repere.jpg"), b"repere").expect("écriture");
    scan(&engine);
    let database = base.join("data/omnivia.sqlite");
    let root = engine.store().album(None, 0, 10).expect("albums").folders[0].id;
    let files = engine
        .store()
        .album(Some(root), 0, 1000)
        .expect("album")
        .files;
    let target = engine
        .store()
        .album(Some(root), 0, 10)
        .expect("album")
        .folders[0]
        .id;
    let trash = |_: &Path| -> Result<(), String> { Err("pas de Corbeille".into()) };
    std::thread::scope(|scope| {
        // Trois utilisateurs pressés, chacun avec sa connexion, sur les mêmes fichiers.
        for worker in 0..3 {
            let (database, files) = (&database, &files);
            scope.spawn(move || {
                let store = Store::connect(database).expect("connexion");
                for file in files.iter().skip(worker).step_by(2) {
                    // Un autre fil a pu passer avant : l’échec est normal.
                    let _ = ops::move_to(&store, file.id, target, None, &trash);
                }
            });
        }
        for _ in 0..5 {
            scan(&engine);
        }
    });
    scan(&engine);
    let count = |dir: &Path| {
        fs::read_dir(dir)
            .expect("lecture")
            .filter(|e| e.as_ref().is_ok_and(|e| e.path().is_file()))
            .count()
    };
    assert!(
        count(&media.join("cible")) > 1,
        "aucun déplacement effectué"
    );
    assert_eq!(count(&media) + count(&media.join("cible")), FILES + 1);
    assert_eq!(
        engine.store().summary().expect("résumé").images,
        i64::try_from(FILES + 1).expect("nombre")
    );
    let _ = fs::remove_dir_all(base);
}

#[test]
fn un_fichier_retire_de_l_index_pendant_sa_lecture_est_ignore() {
    let (base, engine) = lab("retire");
    fs::write(base.join("media/a.jpg"), b"contenu").expect("écriture");
    let (stop, seen) = (AtomicBool::new(false), AtomicU64::new(0));
    engine
        .inventory(&Scope::All, &stop, &seen)
        .expect("inventaire");
    let store = engine.store();
    let pending = store.pending_files(0, 16).expect("à lire");
    let file = pending.first().expect("un fichier");
    // Une action de l’utilisateur passe entre la liste et l’écriture.
    store.forget_file(file.id).expect("retrait");
    store
        .set_content(file, &[0; 32], &Default::default())
        .expect("écriture ignorée");
    assert_eq!(store.summary().expect("résumé").images, 0);
    let _ = fs::remove_dir_all(base);
}
