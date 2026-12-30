//! Tests sur un vrai Windows. Ils ne touchent que des fichiers qu’ils créent.
#![cfg(windows)]

use std::fs;
use std::path::PathBuf;

use omnivia_platform::{fsops, recycle, thumbs, Error};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("omnivia-test-{}-{name}", std::process::id()));
    fs::create_dir_all(&dir).expect("dossier de test");
    dir
}

#[test]
fn fichier_local_envoye_a_la_corbeille() {
    let file = scratch("recycle").join("été à supprimer.txt");
    fs::write(&file, b"test").expect("fichier de test");
    recycle::recycle(&file).expect("envoi à la Corbeille");
    assert!(!file.exists());
}

#[test]
fn partage_reseau_refuse_et_fichier_intact() {
    let file = scratch("unc").join("garder.txt");
    fs::write(&file, b"test").expect("fichier de test");
    let text = file.to_string_lossy().into_owned();
    // Partage administratif de la machine locale : c’est un chemin réseau.
    let unc = PathBuf::from(format!("\\\\localhost\\{}$\\{}", &text[..1], &text[3..]));
    // Un compte sans élévation peut ne pas y avoir accès.
    if !unc.exists() {
        println!("NON VÉRIFIÉ : partage administratif inaccessible depuis ce compte");
        return;
    }
    assert!(matches!(
        recycle::recycle(&unc),
        Err(Error::NoRecycleBin(_))
    ));
    assert!(file.exists());
}

#[test]
fn fichier_absent_signale() {
    let missing = scratch("absent").join("rien.txt");
    assert!(matches!(recycle::recycle(&missing), Err(Error::NotFound)));
}

#[test]
fn miniature_d_une_image_bmp() {
    // BMP 2 x 2 en 24 bits, construit à la main.
    let mut bmp = vec![b'B', b'M'];
    for v in [70u32, 0, 54, 40, 2, 2] {
        bmp.extend(v.to_le_bytes());
    }
    bmp.extend(1u16.to_le_bytes());
    bmp.extend(24u16.to_le_bytes());
    for v in [0u32, 16, 0, 0, 0, 0] {
        bmp.extend(v.to_le_bytes());
    }
    bmp.extend([0x80u8; 16]);
    let file = scratch("thumb").join("image.bmp");
    fs::write(&file, bmp).expect("image de test");
    let found = thumbs::has_thumbnail(&file).expect("appel au shell");
    println!("::notice title=Miniature BMP::{found}");
    let (width, height, data) = thumbs::rgba(&file, 64).expect("pixels de la miniature");
    assert_eq!(data.len(), (width * height * 4) as usize);
    // Gris uni : les trois composantes restent égales.
    assert!(data[0].abs_diff(data[2]) < 8);
}

#[test]
fn remplacement_et_renommage_sans_ecrasement() {
    let dir = scratch("fsops");
    let (target, new, other) = (
        dir.join("été.txt"),
        dir.join(".omnivia-tmp.txt"),
        dir.join("autre.txt"),
    );
    fs::write(&target, b"ancien").expect("fichier");
    let created = fs::metadata(&target)
        .and_then(|m| m.created())
        .expect("date");
    fs::write(&new, b"nouveau").expect("fichier");
    fsops::replace(&target, &new).expect("remplacement");
    assert_eq!(fs::read(&target).expect("lecture"), b"nouveau");
    assert!(!new.exists());
    let after = fs::metadata(&target)
        .and_then(|m| m.created())
        .expect("date");
    assert_eq!(after, created, "date de création conservée");

    fs::write(&other, b"autre").expect("fichier");
    assert!(fsops::rename_new(&target, &other).is_err());
    assert_eq!(fs::read(&other).expect("intact"), b"autre");
    fsops::rename_new(&target, &dir.join("Été.txt")).expect("changement de casse");
}

#[test]
fn impression_vers_un_pdf() {
    use omnivia_platform::print::{self, Job, Page};

    let printers = print::printers().expect("liste des imprimantes");
    for printer in &printers {
        println!(
            "imprimante : {}{}{}",
            printer.name,
            if printer.default {
                " (par défaut)"
            } else {
                ""
            },
            printer
                .problem
                .map(|p| format!(" [{p}]"))
                .unwrap_or_default()
        );
    }
    let name = "Microsoft Print to PDF";
    if !printers.iter().any(|p| p.name == name) {
        println!("NON VÉRIFIÉ : « {name} » absente, aucune impression envoyée");
        return;
    }
    let papers = print::papers(name).expect("formats de papier");
    let a4 = papers.iter().find(|p| p.id == 9).expect("A4 proposé");
    assert!((a4.size.0 - 210.0).abs() < 1.0 && (a4.size.1 - 297.0).abs() < 1.0);
    let output = std::env::temp_dir().join(format!("omnivia-{}.pdf", std::process::id()));
    let pixels = [40u8, 90, 200, 255].repeat(400 * 300);
    print::print(
        &Job {
            printer: name,
            mode: None,
            paper: a4.id,
            landscape: true,
            copies: 2,
            title: "Essai Omnivia",
            output: Some(&output),
        },
        &Page {
            pixels: &pixels,
            width: 400,
            height: 300,
            target: (20.0, 20.0, 200.0, 150.0),
        },
    )
    .expect("impression");
    // La file d’impression écrit le fichier après la fin de l’appel.
    let mut bytes = Vec::new();
    for _ in 0..100 {
        bytes = std::fs::read(&output).unwrap_or_default();
        if bytes.windows(5).any(|w| w == b"%%EOF") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    assert!(bytes.starts_with(b"%PDF"), "{} octets", bytes.len());
    println!("PDF de {} octets écrit", bytes.len());
    let _ = std::fs::remove_file(output);
}

#[test]
fn localsend_cherche_sans_erreur() {
    match omnivia_platform::outbox::localsend() {
        Some(program) => println!("LocalSend trouvé : {}", program.display()),
        None => println!("LocalSend non trouvé sur ce PC"),
    }
}
