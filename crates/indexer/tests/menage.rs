//! Ménage : cache borné, sauvegardes récentes gardées, fichiers de travail abandonnés.

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use omnivia_indexer::cleanup;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

fn lab(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("omnivia-menage-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dossier d’essai");
    dir
}

#[test]
fn le_cache_perd_d_abord_ce_qui_n_a_pas_servi() {
    let dir = lab("cache");
    let now = SystemTime::now();
    for i in 0..10u32 {
        let path = dir.join(format!("{i}.jpg"));
        fs::write(&path, [0; 100]).expect("écriture");
        let file = fs::File::options().write(true).open(&path).expect("date");
        file.set_modified(now - DAY * (20 - i)).expect("date");
    }
    // La plus ancienne vient de servir.
    cleanup::touch(&dir.join("0.jpg"));
    assert_eq!(cleanup::limit_cache(&dir, 1000), 0);
    assert_eq!(cleanup::limit_cache(&dir, 500), 600);
    let mut left: Vec<_> = fs::read_dir(&dir)
        .expect("lecture")
        .map(|e| e.expect("entrée").file_name().into_string().expect("nom"))
        .collect();
    left.sort();
    assert_eq!(left, ["0.jpg", "7.jpg", "8.jpg", "9.jpg"]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn une_sauvegarde_recente_ou_inconnue_est_toujours_gardee() {
    let dir = lab("sauvegardes");
    let now = SystemTime::now();
    let name = |days: u32| {
        let at = (now - DAY * days).duration_since(UNIX_EPOCH).expect("date");
        format!("{}-photo.jpg", at.as_nanos())
    };
    for days in [90, 60, 40, 10, 1] {
        fs::write(dir.join(name(days)), [0; 100]).expect("écriture");
    }
    fs::write(dir.join("note de l’utilisateur.jpg"), [0; 100]).expect("écriture");
    let old = |max| cleanup::old_backups(&dir, now, DAY * 30, max);
    assert!(old(600).is_empty(), "sous la limite, rien ne part");
    assert_eq!(old(450), [dir.join(name(90)), dir.join(name(60))]);
    // Même sans place, seules celles de plus de 30 jours partent.
    assert_eq!(old(0).len(), 3);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn seule_une_copie_de_travail_abandonnee_est_reconnue() {
    let dir = lab("travail");
    let path = dir.join("fichier");
    fs::write(&path, b"copie").expect("écriture");
    let info = fs::metadata(&path).expect("infos");
    let other = format!(".omnivia-tmp-{}-a.jpg", std::process::id() ^ 1);
    let mine = format!(".omnivia-tmp-{}-a.jpg", std::process::id());
    let later = SystemTime::now() + DAY * 2;
    assert!(cleanup::abandoned(&other, &info, later));
    assert!(!cleanup::abandoned(&other, &info, SystemTime::now()));
    assert!(!cleanup::abandoned(&mine, &info, later));
    for name in [
        "a.jpg",
        ".omnivia-tmp-a.jpg",
        ".omnivia-tmp-12",
        ".omnivia-notes",
    ] {
        assert!(!cleanup::abandoned(name, &info, later), "{name}");
    }
    let folder = fs::metadata(&dir).expect("infos");
    assert!(!cleanup::abandoned(&other, &folder, later));
    let _ = fs::remove_dir_all(dir);
}

/// La date de création ne se choisit que sous Windows.
#[cfg(windows)]
#[test]
fn l_analyse_retire_une_copie_abandonnee_et_garde_les_autres() {
    use omnivia_indexer::{Engine, Scope};
    use std::os::windows::fs::FileTimesExt;
    use std::sync::atomic::{AtomicBool, AtomicU64};

    let base = lab("analyse");
    let media = base.join("media");
    fs::create_dir_all(&media).expect("dossier");
    let other = std::process::id() ^ 1;
    let old = media.join(format!(".omnivia-tmp-{other}-a.jpg"));
    let recent = media.join(format!(".omnivia-tmp-{other}-b.jpg"));
    let photo = media.join("a.jpg");
    for path in [&old, &recent, &photo] {
        fs::write(path, b"contenu").expect("écriture");
    }
    let past = fs::FileTimes::new().set_created(SystemTime::now() - DAY * 3);
    for path in [&old, &photo] {
        let file = fs::File::options().write(true).open(path).expect("date");
        file.set_times(past).expect("date");
    }
    let store = omnivia_store::Store::open(&base.join("omnivia.sqlite")).expect("base");
    store.add_custom_root(&media).expect("emplacement");
    let engine = Engine::new(store);
    engine
        .inventory(&Scope::All, &AtomicBool::new(false), &AtomicU64::new(0))
        .expect("inventaire");
    assert!(!old.exists(), "copie abandonnée");
    assert!(recent.exists() && photo.exists());
    assert_eq!(engine.store().summary().expect("résumé").images, 1);
    drop(engine);
    let _ = fs::remove_dir_all(base);
}
