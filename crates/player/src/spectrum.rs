//! Spectre d’un extrait sonore, calculé d’avance pour suivre la lecture. Le son
//! est décodé par le FFmpeg fourni ; ni le fichier ni la lecture ne sont touchés.

use std::f32::consts::PI;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::convert::decode;

/// Barres affichées, des graves aux aigus.
pub const BANDS: usize = 16;
/// Relevés par seconde.
pub const RATE: usize = 25;
/// Durée d’un extrait, en secondes.
pub const SECONDS: usize = 30;

const SAMPLES: usize = 22_050;
const WINDOW: usize = 1024;
/// Limites des bandes, en hertz.
const LOW: f32 = 50.0;
const HIGH: f32 = 10_000.0;
/// Du silence affiché au niveau plein, en décibels.
const FLOOR: f32 = -62.0;
const FULL: f32 = -14.0;

pub struct Spectrum {
    program: PathBuf,
    folder: PathBuf,
    next: AtomicU64,
}

impl Spectrum {
    /// `folder` ne reçoit que des fichiers temporaires : il est vidé au départ.
    pub fn new(program: PathBuf, folder: PathBuf) -> Option<Self> {
        if !program.is_file() {
            return None;
        }
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).ok()?;
        Some(Self {
            program,
            folder,
            next: AtomicU64::new(0),
        })
    }

    /// Niveaux de 0 à 255, `BANDS` par relevé, à partir de `from_ms`. Vide après la fin.
    pub fn levels(&self, source: &Path, from_ms: u64) -> std::io::Result<Vec<u8>> {
        let number = self.next.fetch_add(1, Ordering::Relaxed);
        let target = self.folder.join(format!("spectre-{number}.wav"));
        let start = format!("{}.{:03}", from_ms / 1000, from_ms % 1000);
        // Un peu plus long que l’extrait : la dernière fenêtre est entière.
        let length = (SECONDS + 1).to_string();
        let rate = SAMPLES.to_string();
        let decoded = decode(
            &self.program,
            source,
            &target,
            &["-ss", &start],
            &["-t", &length, "-ac", "1", "-ar", &rate],
        )
        .and_then(|()| std::fs::read(&target));
        let _ = std::fs::remove_file(&target);
        Ok(analyze(&samples(&decoded?)))
    }
}

/// Échantillons du bloc « data » d’un WAV 16 bits mono.
fn samples(wav: &[u8]) -> Vec<f32> {
    let mut at = 12;
    while let Some(head) = wav.get(at..at + 8) {
        let size = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        let body = at + 8;
        if &head[..4] == b"data" {
            let end = body.saturating_add(size).min(wav.len());
            return wav[body..end]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| f32::from(i16::from_le_bytes(*p)) / 32_768.0)
                .collect();
        }
        at = body.saturating_add(size).saturating_add(size % 2);
    }
    Vec::new()
}

/// Transformée de Fourier rapide, sur place ; la taille est une puissance de deux.
fn transform(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= n {
        let half = size / 2;
        let angle = -2.0 * PI / size as f32;
        for start in (0..n).step_by(size) {
            for k in 0..half {
                let (sin, cos) = (angle * k as f32).sin_cos();
                let (a, b) = (start + k, start + k + half);
                let (x, y) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                (re[a], im[a]) = (re[a] + x, im[a] + y);
            }
        }
        size *= 2;
    }
}

fn analyze(sound: &[f32]) -> Vec<u8> {
    let window: Vec<f32> = (0..WINDOW)
        .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / WINDOW as f32).cos())
        .collect();
    let edge = |band: usize| LOW * (HIGH / LOW).powf(band as f32 / BANDS as f32);
    let bin = |hertz: f32| (hertz * WINDOW as f32 / SAMPLES as f32) as usize;
    let ranges: Vec<(usize, usize)> = (0..BANDS)
        .map(|band| {
            let first = bin(edge(band)).max(1);
            (first, bin(edge(band + 1)).max(first + 1))
        })
        .collect();
    let mut levels = Vec::new();
    for frame in 0..RATE * SECONDS {
        let start = frame * SAMPLES / RATE;
        let Some(part) = sound.get(start..start + WINDOW) else {
            break;
        };
        let mut re: Vec<f32> = part.iter().zip(&window).map(|(s, w)| s * w).collect();
        let mut im = vec![0.0; WINDOW];
        transform(&mut re, &mut im);
        for (band, &(first, last)) in ranges.iter().enumerate() {
            let peak = (first..last)
                .map(|i| re[i].hypot(im[i]))
                .fold(0.0, f32::max);
            // Une sinusoïde pleine donne 0 dB ; les aigus, plus faibles, sont relevés.
            let decibels = 20.0 * (peak * 4.0 / WINDOW as f32).max(1e-6).log10() + band as f32;
            let level = (decibels - FLOOR) / (FULL - FLOOR);
            levels.push((level.clamp(0.0, 1.0) * 255.0) as u8);
        }
    }
    levels
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// WAV mono d’une note pure.
    pub(crate) fn tone(hertz: f32, seconds: usize) -> Vec<u8> {
        let count = SAMPLES * seconds;
        let mut wav =
            b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x22\x56\0\0\x44\xac\0\0\x02\0\x10\0data"
                .to_vec();
        wav.extend(((count * 2) as u32).to_le_bytes());
        for i in 0..count {
            let value = (2.0 * PI * hertz * i as f32 / SAMPLES as f32).sin();
            wav.extend(((value * 20_000.0) as i16).to_le_bytes());
        }
        let size = wav.len() as u32 - 8;
        wav[4..8].copy_from_slice(&size.to_le_bytes());
        wav
    }

    pub(crate) fn loudest(levels: &[u8]) -> usize {
        let frame = &levels[BANDS * 5..BANDS * 6];
        (0..BANDS).max_by_key(|&band| frame[band]).unwrap_or(0)
    }

    #[test]
    fn graves_a_gauche_aigus_a_droite_silence_a_zero() {
        let low = analyze(&samples(&tone(80.0, 2)));
        let high = analyze(&samples(&tone(6000.0, 2)));
        assert_eq!(low.len() / BANDS, 49);
        assert!(loudest(&low) < 4, "{:?}", &low[BANDS * 5..BANDS * 6]);
        assert!(loudest(&high) > 12, "{:?}", &high[BANDS * 5..BANDS * 6]);
        assert!(analyze(&vec![0.0; SAMPLES]).iter().all(|&level| level == 0));
        assert!(analyze(&samples(b"pas un son")).is_empty());
    }
}
