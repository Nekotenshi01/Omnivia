use std::fs;
use std::path::PathBuf;

use image::{Rgb, RgbImage};
use omnivia_media::edit::{self, Crop, Edit, Format};
use omnivia_media::Fields;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("omnivia-edit-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dossier");
    dir
}

/// Moitié gauche rouge, moitié droite bleue.
fn picture() -> RgbImage {
    RgbImage::from_fn(80, 40, |x, _| {
        Rgb(if x < 40 { [200, 40, 40] } else { [40, 40, 200] })
    })
}

#[test]
fn geometrie_et_reglages() {
    let source = || image::DynamicImage::ImageRgb8(picture());
    let apply = |edit: Edit| edit::apply(source(), &edit).expect("retouche");

    let turned = apply(Edit {
        turns: 1,
        ..Edit::default()
    });
    assert_eq!(turned.dimensions(), (40, 80));
    assert_eq!(turned.get_pixel(0, 0).0, [200, 40, 40, 255]);

    let mirrored = apply(Edit {
        flip_horizontal: true,
        ..Edit::default()
    });
    assert_eq!(mirrored.get_pixel(0, 0).0[2], 200);

    let cropped = apply(Edit {
        crop: Some(Crop {
            x: 0.5,
            y: 0.0,
            width: 0.5,
            height: 0.5,
        }),
        ..Edit::default()
    });
    assert_eq!(cropped.dimensions(), (40, 20));
    assert_eq!(cropped.get_pixel(0, 0).0[2], 200);

    let gray = apply(Edit {
        saturation: -100,
        ..Edit::default()
    });
    let p = gray.get_pixel(0, 0).0;
    assert!(p[0] == p[1] && p[1] == p[2]);

    for (edit, channel, higher) in [
        (
            Edit {
                brightness: 40,
                ..Edit::default()
            },
            1,
            true,
        ),
        (
            Edit {
                exposure: -50,
                ..Edit::default()
            },
            0,
            false,
        ),
        (
            Edit {
                contrast: 50,
                ..Edit::default()
            },
            1,
            false,
        ),
        (
            Edit {
                temperature: 50,
                ..Edit::default()
            },
            0,
            true,
        ),
    ] {
        let value = apply(edit.clone()).get_pixel(10, 10).0[channel];
        let before = source().to_rgb8().get_pixel(10, 10).0[channel];
        assert_eq!(value > before, higher, "{edit:?} : {before} -> {value}");
        assert_ne!(value, before, "{edit:?}");
    }

    let sharp = apply(Edit {
        sharpness: 100,
        ..Edit::default()
    });
    assert!(sharp.get_pixel(39, 10).0[0] > 200);
    let small = apply(Edit {
        resize: Some((20, 10)),
        ..Edit::default()
    });
    assert_eq!(small.dimensions(), (20, 10));
    assert!(edit::apply(
        source(),
        &Edit {
            resize: Some((0, 10)),
            ..Edit::default()
        }
    )
    .is_err());
}

#[test]
fn export_sans_toucher_a_l_original_ni_ecraser() {
    let dir = folder("export");
    let source = dir.join("photo.jpg");
    picture().save(&source).expect("image");
    let fields = Fields {
        title: Some("Port".into()),
        date: Some("2020-05-06 10:11:12".into()),
        ..Fields::default()
    };
    omnivia_media::write(&source, &fields, &dir.join("sauvegardes")).expect("métadonnées");
    let original = fs::read(&source).expect("lecture");

    let turn = Edit {
        turns: 1,
        ..Edit::default()
    };
    for format in [
        Format::Jpeg,
        Format::Png,
        Format::Webp,
        Format::Tiff,
        Format::Bmp,
    ] {
        let target = dir.join(format!("copie.{}", format.extension()));
        let warnings = edit::export(&source, &turn, format, &target).expect("export");
        assert_eq!(warnings.is_empty(), format == Format::Jpeg, "{format:?}");
        let result = image::open(&target).expect("relecture");
        assert_eq!((result.width(), result.height()), (40, 80), "{format:?}");
    }
    // Les informations suivent dans le JPEG.
    let kept = omnivia_media::read(&dir.join("copie.jpg"))
        .expect("lecture")
        .fields;
    assert_eq!(kept.title.as_deref(), Some("Port"));
    assert_eq!(kept.date.as_deref(), Some("2020-05-06 10:11:12"));

    let before = fs::read(dir.join("copie.png")).expect("lecture");
    assert!(edit::export(&source, &turn, Format::Png, &dir.join("copie.png")).is_err());
    assert!(edit::export(&source, &turn, Format::Png, &source).is_err());
    assert_eq!(fs::read(dir.join("copie.png")).expect("lecture"), before);
    assert_eq!(fs::read(&source).expect("lecture"), original);
    assert!(fs::read_dir(&dir).expect("dossier").all(|e| !e
        .expect("entrée")
        .file_name()
        .to_string_lossy()
        .starts_with(".omnivia-tmp")));
    fs::remove_dir_all(dir).expect("nettoyage");
}
