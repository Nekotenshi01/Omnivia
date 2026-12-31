use std::fs;
use std::path::PathBuf;

use omnivia_core::exclusion::ExclusionKind;
use omnivia_core::settings::{Accent, Settings, Theme};
use omnivia_store::{Error, Origin, Store};

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("omnivia-{}-{name}", std::process::id()));
        fs::create_dir_all(&dir).expect("dossier de test");
        Self(dir)
    }
    fn dir(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir_all(&path).expect("sous-dossier");
        path
    }
    fn open(&self) -> Store {
        Store::open(&self.0.join("omnivia.sqlite")).expect("ouverture")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn reglages_emplacements_et_exclusions_persistent() {
    let scratch = Scratch::new("persist");
    let photos = scratch.dir("Été 2024 📷");
    {
        let store = scratch.open();
        assert_eq!(store.settings().expect("défaut"), Settings::default());
        let settings = Settings {
            theme: Theme::Light,
            accent: Accent::from("#0a8f8f".to_owned()),
            ..Settings::default()
        };
        store.save_settings(settings).expect("réglages");
        store.add_custom_root(&photos).expect("emplacement");
        store
            .add_pattern_exclusion(ExclusionKind::Extension, ".TMP")
            .expect("exclusion");
    }
    let store = scratch.open();
    let settings = store.settings().expect("relecture");
    assert_eq!(
        (settings.theme, String::from(settings.accent)),
        (Theme::Light, "#0a8f8f".to_owned())
    );
    let roots = store.roots().expect("emplacements");
    assert_eq!(roots.len(), 1);
    assert!(roots[0].available && roots[0].display.contains("Été 2024 📷"));
    assert_eq!(store.exclusions().expect("exclusions")[0].value, "tmp");
}

#[test]
fn recouvrements_refuses() {
    let scratch = Scratch::new("overlap");
    let parent = scratch.dir("a");
    let child = scratch.dir("a/b");
    let store = scratch.open();
    store.add_custom_root(&parent).expect("emplacement");
    assert!(matches!(
        store.add_custom_root(&parent),
        Err(Error::RootExists)
    ));
    assert!(matches!(
        store.add_custom_root(&child),
        Err(Error::RootInside)
    ));
    assert!(matches!(
        store.add_custom_root(&scratch.0),
        Err(Error::RootContains)
    ));
    assert!(matches!(
        store.add_custom_root(&scratch.0.join("absent")),
        Err(Error::Invalid)
    ));
}

#[test]
fn dossier_windows_suivi_desactivable_mais_pas_retirable() {
    let scratch = Scratch::new("known");
    let (old, new) = (scratch.dir("old"), scratch.dir("new"));
    let store = scratch.open();
    store
        .ensure_known_root(Origin::Pictures, &old)
        .expect("premier");
    store
        .ensure_known_root(Origin::Pictures, &new)
        .expect("déplacé");
    let roots = store.roots().expect("emplacements");
    assert_eq!(roots.len(), 1);
    assert!(roots[0].display.ends_with("new"));
    let id = roots[0].id;
    store.set_root_enabled(id, false).expect("désactivation");
    store
        .ensure_known_root(Origin::Pictures, &new)
        .expect("relance");
    assert!(!store.roots().expect("emplacements")[0].enabled);
    assert!(matches!(store.remove_root(id), Err(Error::KnownRoot)));
}

#[test]
fn retrait_sans_toucher_au_disque_et_absence_signalee() {
    let scratch = Scratch::new("remove");
    let folder = scratch.dir("usb");
    fs::write(folder.join("photo.jpg"), b"x").expect("fichier");
    let store = scratch.open();
    store.add_custom_root(&folder).expect("emplacement");
    let id = store.roots().expect("emplacements")[0].id;
    store.remove_root(id).expect("retrait");
    assert!(folder.join("photo.jpg").is_file());
    store.add_custom_root(&folder).expect("de nouveau");
    fs::remove_dir_all(&folder).expect("débranchement simulé");
    let roots = store.roots().expect("emplacements");
    assert!(!roots[0].available, "l’emplacement reste, marqué absent");
}

#[test]
fn exclusion_en_double_ou_invalide() {
    let scratch = Scratch::new("excl");
    let store = scratch.open();
    store
        .add_pattern_exclusion(ExclusionKind::Name, "cache*")
        .expect("ajout");
    assert!(matches!(
        store.add_pattern_exclusion(ExclusionKind::Name, "cache*"),
        Err(Error::ExclusionExists)
    ));
    assert!(matches!(
        store.add_pattern_exclusion(ExclusionKind::Name, "*"),
        Err(Error::Invalid)
    ));
}

#[test]
fn base_endommagee_refusee_et_conservee() {
    let scratch = Scratch::new("corrupt");
    let file = scratch.0.join("omnivia.sqlite");
    fs::write(&file, vec![b'x'; 4096]).expect("fichier abîmé");
    assert!(Store::open(&file).is_err());
    assert_eq!(fs::read(&file).expect("intact").len(), 4096);
}
