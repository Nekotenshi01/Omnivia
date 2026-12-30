//! Dates écrites dans les noms de fichiers et forme commune des dates.
//! Une date est « AAAA », « AAAA-MM-JJ » ou « AAAA-MM-JJ hh:mm:ss » : l’ordre du
//! texte est l’ordre du temps. Aucun fuseau n’est inventé.

fn valid_day(year: u32, month: u32, day: u32) -> bool {
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 28 + u32::from(leap),
        _ => return false,
    };
    (1900..=2099).contains(&year) && (1..=days).contains(&day)
}

/// Suites de chiffres du texte, avec leur position.
fn numbers(text: &[u8]) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < text.len() {
        if text[i].is_ascii_digit() {
            let start = i;
            while i < text.len() && text[i].is_ascii_digit() {
                i += 1;
            }
            // Des chiffres ASCII sont toujours du texte valide.
            found.push((start, std::str::from_utf8(&text[start..i]).unwrap_or("")));
        } else {
            i += 1;
        }
    }
    found
}

fn value(digits: &str) -> u32 {
    digits.parse().unwrap_or(u32::MAX)
}

fn day(year: &str, month: &str, day: &str) -> Option<String> {
    let (y, m, d) = (value(year), value(month), value(day));
    (year.len() == 4 && month.len() == 2 && day.len() == 2 && valid_day(y, m, d))
        .then(|| format!("{y:04}-{m:02}-{d:02}"))
}

fn clock(hours: u32, minutes: u32, seconds: u32) -> Option<String> {
    (hours < 24 && minutes < 60 && seconds < 60)
        .then(|| format!("{hours:02}:{minutes:02}:{seconds:02}"))
}

/// Un seul caractère de séparation entre deux suites de chiffres.
fn separator(text: &[u8], left: (usize, &str), right: (usize, &str)) -> Option<u8> {
    let end = left.0 + left.1.len();
    (right.0 == end + 1).then(|| text[end])
}

/// Heure placée juste après la date : « _123456 » ou « 12.34.56 ».
fn following_time(text: &[u8], rest: &[(usize, &str)], date_end: usize) -> Option<String> {
    let first = *rest.first()?;
    if first.0 != date_end + 1 || !b" _-.T".contains(&text[date_end]) {
        return None;
    }
    if first.1.len() == 6 {
        let h = first.1;
        return clock(value(&h[..2]), value(&h[2..4]), value(&h[4..]));
    }
    let [a, b, c] = [first, *rest.get(1)?, *rest.get(2)?];
    let same = separator(text, a, b)?;
    let valid = b"h.-:".contains(&same) && [a, b, c].iter().all(|n| n.1.len() == 2);
    (valid && separator(text, b, c).is_some()).then(|| clock(value(a.1), value(b.1), value(c.1)))?
}

/// Première date plausible écrite dans un nom, sans son extension.
#[must_use]
pub fn from_file_name(name: &str) -> Option<String> {
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let text = stem.as_bytes();
    let found = numbers(text);
    for i in 0..found.len() {
        let first = found[i];
        // AAAAMMJJ d’un seul bloc.
        let mut candidate = (first.1.len() == 8)
            .then(|| day(&first.1[..4], &first.1[4..6], &first.1[6..]))
            .flatten()
            .map(|date| (date, i + 1));
        // JJ.MM.AAAA ou AAAA-MM-JJ, avec le même séparateur.
        if candidate.is_none() && i + 2 < found.len() {
            let (second, third) = (found[i + 1], found[i + 2]);
            let sep = separator(text, first, second);
            if sep.is_some_and(|s| b".-_ ".contains(&s)) && sep == separator(text, second, third) {
                candidate = day(first.1, second.1, third.1)
                    .or_else(|| day(third.1, second.1, first.1))
                    .map(|date| (date, i + 3));
            }
        }
        if let Some((date, next)) = candidate {
            let last = found[next - 1];
            let time = following_time(text, &found[next..], last.0 + last.1.len());
            return Some(match time {
                Some(time) => format!("{date} {time}"),
                None => date,
            });
        }
    }
    None
}

/// Ramène à la forme commune une date lue dans un fichier ou saisie.
/// Accepte « 2010:01:15 12:00:00 », « 2010-01-15T12:00 », « 20100115 », « 2010 ».
#[must_use]
pub fn normalize(input: &str) -> Option<String> {
    let input = input.trim().trim_matches(['"', '\0']);
    let found = numbers(input.as_bytes());
    let (first, mut next) = (*found.first()?, 1);
    if first.0 != 0 {
        return None;
    }
    let date = if first.1.len() == 8 {
        day(&first.1[..4], &first.1[4..6], &first.1[6..])?
    } else if first.1.len() == 4 && found.len() == 1 && input.len() == 4 {
        return (1900..=2099)
            .contains(&value(first.1))
            .then(|| input.to_owned());
    } else {
        next = 3;
        day(first.1, found.get(1)?.1, found.get(2)?.1)?
    };
    let Some(hours) = found.get(next) else {
        return Some(date);
    };
    let time = if hours.1.len() == 6 {
        clock(
            value(&hours.1[..2]),
            value(&hours.1[2..4]),
            value(&hours.1[4..]),
        )?
    } else {
        let minutes = *found.get(next + 1)?;
        // « +01:00 » après les minutes est un fuseau, pas des secondes.
        let seconds = found
            .get(next + 2)
            .filter(|s| separator(input.as_bytes(), minutes, **s) == Some(b':'))
            .map_or(0, |s| value(s.1));
        clock(value(hours.1), value(minutes.1), seconds)?
    };
    Some(format!("{date} {time}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(n: &str) -> Option<String> {
        from_file_name(n)
    }

    #[test]
    fn formes_reconnues_dans_un_nom() {
        assert_eq!(name("image.15.01.2010.png").as_deref(), Some("2010-01-15"));
        assert_eq!(name("2010-01-15 soirée.jpg").as_deref(), Some("2010-01-15"));
        assert_eq!(
            name("IMG_20100115_123456.jpg").as_deref(),
            Some("2010-01-15 12:34:56")
        );
        assert_eq!(
            name("Capture 2010-01-15 12.34.56.png").as_deref(),
            Some("2010-01-15 12:34:56")
        );
        assert_eq!(
            name("scan 29_02_2012 (2).tif").as_deref(),
            Some("2012-02-29")
        );
    }

    #[test]
    fn faux_positifs_refuses() {
        for n in [
            "IMG_1234.jpg",
            "29.02.2011.jpg",
            "31.04.2010.jpg",
            "15.13.2010.jpg",
            "1234567890123.jpg",
            "15.01-2010.jpg",
            "version 1.2.2010.jpg",
            "photo 8000x6000.jpg",
        ] {
            assert_eq!(name(n), None, "{n}");
        }
    }

    #[test]
    fn dates_de_fichiers_normalisees() {
        for (input, expected) in [
            ("2010:01:15 12:00:05", "2010-01-15 12:00:05"),
            ("2010-01-15T12:00+01:00", "2010-01-15 12:00:00"),
            ("20100115", "2010-01-15"),
            ("2010", "2010"),
        ] {
            assert_eq!(normalize(input).as_deref(), Some(expected), "{input}");
        }
        assert_eq!(normalize("0000:00:00 00:00:00"), None);
        assert_eq!(normalize("hier"), None);
    }
}
