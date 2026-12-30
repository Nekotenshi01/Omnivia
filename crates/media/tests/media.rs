//! Lecture, écriture et miniatures sur de vrais fichiers créés par l’essai.

use std::fs;
use std::path::PathBuf;

use omnivia_media::{read, thumbnail, write, Error, Fields};

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("omnivia-media-{}-{name}", std::process::id()));
        fs::create_dir_all(&dir).expect("dossier d’essai");
        Self(dir)
    }

    fn image(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        image::RgbImage::from_fn(64, 32, |x, y| [x as u8 * 4, y as u8 * 8, 100].into())
            .save(&path)
            .expect("image");
        path
    }

    fn backups(&self) -> PathBuf {
        self.0.join("sauvegardes")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn all_fields() -> Fields {
    Fields {
        title: Some("Été à la mer".into()),
        author: Some("Zoé Müller".into()),
        description: Some("Plage <nord> & dunes".into()),
        comment: Some("Très beau 📷".into()),
        date: Some("2010-01-15 12:34:56".into()),
    }
}

/// Bloc EXIF écrit à la main, en octets de poids fort d’abord comme beaucoup
/// d’appareils : modèle, date de prise de vue et données propres à l’appareil.
fn camera_exif(path: &PathBuf) {
    let entry = |tag: u16, kind: u16, count: u32, value: u32| {
        [
            tag.to_be_bytes().to_vec(),
            kind.to_be_bytes().to_vec(),
            count.to_be_bytes().to_vec(),
            value.to_be_bytes().to_vec(),
        ]
        .concat()
    };
    // Table principale à 8, sous-table Exif à 38, valeurs à partir de 68.
    let mut tiff = b"MM\0*\0\0\0\x08".to_vec();
    tiff.extend(2u16.to_be_bytes());
    tiff.extend(entry(0x0110, 2, 10, 68));
    tiff.extend(entry(0x8769, 4, 1, 38));
    tiff.extend(0u32.to_be_bytes());
    tiff.extend(2u16.to_be_bytes());
    tiff.extend(entry(0x9003, 2, 20, 78));
    tiff.extend(entry(0x927C, 7, 8, 98));
    tiff.extend(0u32.to_be_bytes());
    assert_eq!(tiff.len(), 68);
    tiff.extend(b"Modele 3X\0");
    tiff.extend(b"2001:02:03 04:05:06\0");
    tiff.extend(b"APPAREIL");

    let jpeg = fs::read(path).expect("lecture");
    let mut out = jpeg[..2].to_vec();
    out.extend([0xFF, 0xE1]);
    out.extend((tiff.len() as u16 + 8).to_be_bytes());
    out.extend(b"Exif\0\0");
    out.extend(tiff);
    out.extend(&jpeg[2..]);
    fs::write(path, out).expect("préparation");
}

/// Les pixels décodés, pour vérifier que l’image n’a pas bougé.
fn pixels(path: &PathBuf) -> Vec<u8> {
    image::open(path)
        .expect("image lisible")
        .to_rgb8()
        .into_raw()
}

#[test]
fn jpeg_ecrit_puis_relu_sans_toucher_a_l_image() {
    let scratch = Scratch::new("jpeg");
    let path = scratch.image("photo été.jpg");
    // Informations déjà présentes, qui doivent survivre.
    camera_exif(&path);
    let (before, original) = (pixels(&path), fs::read(&path).expect("lecture"));
    assert_eq!(
        read(&path).expect("métadonnées").fields.date.as_deref(),
        Some("2001-02-03 04:05:06")
    );

    let written = write(&path, &all_fields(), &scratch.backups()).expect("écriture");

    let data = read(&path).expect("relecture");
    assert_eq!(data.fields, all_fields());
    assert_eq!(pixels(&path), before);
    for group in ["exif", "iptc", "xmp"] {
        assert!(data.tags.iter().any(|t| t.group == group), "{group}");
    }
    assert!(
        data.tags.iter().any(|t| t.value == "Modele 3X"),
        "{:?}",
        data.tags
    );
    // Les données propres à l’appareil n’ont pas bougé.
    let bytes = fs::read(&path).expect("lecture");
    assert!(bytes.windows(8).any(|w| w == b"APPAREIL"));
    // L’original est conservé à l’identique.
    assert_eq!(fs::read(written.backup).expect("sauvegarde"), original);

    // Une seconde modification ne change que ce qui est demandé ; vide = effacé.
    let changes = Fields {
        title: Some("Autre titre".into()),
        comment: Some(String::new()),
        ..Fields::default()
    };
    write(&path, &changes, &scratch.backups()).expect("seconde écriture");
    let fields = read(&path).expect("relecture").fields;
    assert_eq!(fields.title.as_deref(), Some("Autre titre"));
    assert_eq!(fields.comment, None);
    assert_eq!(fields.author, all_fields().author);
    assert_eq!(fields.date, all_fields().date);
    // Un texte effacé ne reste pas caché dans le fichier.
    let bytes = fs::read(&path).expect("lecture");
    let gone: Vec<u8> = "Très beau"
        .encode_utf16()
        .flat_map(u16::to_be_bytes)
        .collect();
    assert!(!bytes.windows(gone.len()).any(|w| w == gone));
    assert!(!bytes
        .windows(9)
        .any(|w| w == "Très beau".as_bytes().get(..9).unwrap_or_default()));
    // Aucune copie de travail oubliée.
    let leftovers = fs::read_dir(&scratch.0)
        .expect("liste")
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(".omnivia-"))
        .count();
    assert_eq!(leftovers, 0);
}

#[test]
fn png_ecrit_en_xmp() {
    let scratch = Scratch::new("png");
    let path = scratch.image("image.png");
    let before = pixels(&path);
    write(&path, &all_fields(), &scratch.backups()).expect("écriture");
    assert_eq!(read(&path).expect("relecture").fields, all_fields());
    assert_eq!(pixels(&path), before);
}

#[test]
fn audio_etiquettes_ecrites() {
    let scratch = Scratch::new("audio");
    // FLAC minimal : signature et bloc d’information d’un flux d’une seconde.
    let mut flac = b"fLaC\x80\x00\x00\x22\x10\x00\x10\x00\x00\x00\x00\x00\x00\x00".to_vec();
    flac.extend([0x0A, 0xC4, 0x40, 0xF0, 0x00, 0x00, 0xAC, 0x44]);
    flac.extend([0; 16]);
    let path = scratch.0.join("morceau.flac");
    fs::write(&path, flac).expect("audio");
    let written = write(&path, &all_fields(), &scratch.backups()).expect("écriture");
    assert_eq!(written.warnings, ["description_unsupported"]);
    let fields = read(&path).expect("relecture").fields;
    assert_eq!(fields.title, all_fields().title);
    assert_eq!(fields.author, all_fields().author);
    assert_eq!(fields.date, all_fields().date);
}

#[test]
fn formats_en_lecture_seule_et_fichiers_abimes_intacts() {
    let scratch = Scratch::new("refus");
    let gif = scratch.image("image.gif");
    assert!(read(&gif).expect("lecture").writable.is_empty());
    assert!(matches!(
        write(&gif, &all_fields(), &scratch.backups()),
        Err(Error::Unsupported)
    ));
    let broken = scratch.0.join("abime.jpg");
    fs::write(&broken, [0xFF, 0xD8, 0x00, 0x01]).expect("fichier");
    assert!(write(&broken, &all_fields(), &scratch.backups()).is_err());
    assert_eq!(fs::read(&broken).expect("intact"), [0xFF, 0xD8, 0x00, 0x01]);
    assert!(!scratch.backups().exists());
}

#[test]
fn miniature_reduite() {
    let scratch = Scratch::new("miniature");
    let bytes = thumbnail(&scratch.image("grande.png"), 16).expect("miniature");
    let small = image::load_from_memory(&bytes).expect("JPEG");
    assert_eq!((small.width(), small.height()), (16, 8));
    let text = scratch.0.join("faux.jpg");
    fs::write(&text, b"pas une image").expect("fichier");
    assert!(thumbnail(&text, 16).is_err());
}

#[test]
fn pochette_integree_a_un_fichier_audio() {
    use lofty::config::WriteOptions;
    use lofty::picture::{MimeType, Picture, PictureType};
    use lofty::tag::{Tag, TagExt, TagType};

    let dir = std::env::temp_dir().join(format!("omnivia-cover-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dossier");
    let path = dir.join("piste.wav");
    let mut wav = b"RIFF\x64\x1f\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\x40\x1f\0\0".to_vec();
    wav.resize(wav.len() + 8000, 0);
    std::fs::write(&path, wav).expect("piste");
    assert!(omnivia_media::cover(&path, 64).is_err());
    let mut png = Vec::new();
    image::RgbImage::from_pixel(100, 80, image::Rgb([10, 20, 30]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("image");
    let mut tag = Tag::new(TagType::Id3v2);
    tag.push_picture(
        Picture::unchecked(png)
            .pic_type(PictureType::CoverFront)
            .mime_type(MimeType::Png)
            .build(),
    );
    tag.save_to_path(&path, WriteOptions::default())
        .expect("étiquette");
    let jpeg = omnivia_media::cover(&path, 64).expect("pochette");
    let small = image::load_from_memory(&jpeg).expect("jpeg");
    assert_eq!((small.width(), small.height()), (64, 51));
    std::fs::remove_dir_all(dir).expect("nettoyage");
}
