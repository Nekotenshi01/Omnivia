//! Mise en page d’une image imprimée. Les mêmes calculs servent à l’aperçu et
//! à l’imprimante. Toutes les longueurs sont en millimètres.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    /// L’image entière dans la zone, sans déformation.
    #[default]
    Contain,
    /// La zone remplie, les bords de l’image coupés.
    Cover,
    /// Taille réelle à 96 points par pouce, coupée si elle dépasse.
    Actual,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    /// Page dans le sens choisi.
    pub page: (f64, f64),
    /// Emplacement de l’image sur la page.
    pub target: Rect,
    /// Partie de l’image imprimée, en fractions de sa largeur et de sa hauteur.
    pub source: Rect,
}

/// `paper` : largeur puis hauteur du papier en portrait. `None` si les marges
/// ne laissent aucune place ou si les dimensions sont nulles.
#[must_use]
pub fn layout(
    image: (u32, u32),
    paper: (f64, f64),
    landscape: bool,
    margin: f64,
    fit: Fit,
) -> Option<Layout> {
    let page = if landscape { (paper.1, paper.0) } else { paper };
    let margin = margin.max(0.0);
    let (room_x, room_y) = (page.0 - 2.0 * margin, page.1 - 2.0 * margin);
    if image.0 == 0 || image.1 == 0 || room_x < 1.0 || room_y < 1.0 {
        return None;
    }
    let (width, height) = (f64::from(image.0), f64::from(image.1));
    let scale = match fit {
        Fit::Contain => (room_x / width).min(room_y / height),
        Fit::Cover => (room_x / width).max(room_y / height),
        Fit::Actual => 25.4 / 96.0,
    };
    let (full_x, full_y) = (width * scale, height * scale);
    let (shown_x, shown_y) = (full_x.min(room_x), full_y.min(room_y));
    let (part_x, part_y) = (shown_x / full_x, shown_y / full_y);
    Some(Layout {
        page,
        target: Rect {
            x: margin + (room_x - shown_x) / 2.0,
            y: margin + (room_y - shown_y) / 2.0,
            width: shown_x,
            height: shown_y,
        },
        source: Rect {
            x: (1.0 - part_x) / 2.0,
            y: (1.0 - part_y) / 2.0,
            width: part_x,
            height: part_y,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const A4: (f64, f64) = (210.0, 297.0);

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn ajuster_remplir_et_taille_reelle() {
        let whole = layout((4000, 3000), A4, true, 10.0, Fit::Contain).expect("page");
        assert_eq!(whole.page, (297.0, 210.0));
        assert!(close(whole.target.height, 190.0) && close(whole.target.width, 253.333));
        assert!(close(whole.target.x, (297.0 - 253.333) / 2.0));
        assert!(close(whole.source.width, 1.0));

        let full = layout((4000, 3000), A4, true, 10.0, Fit::Cover).expect("page");
        assert!(close(full.target.width, 277.0) && close(full.target.height, 190.0));
        assert!(full.source.height < 1.0 && close(full.source.width, 1.0));

        let actual = layout((96, 96), A4, false, 0.0, Fit::Actual).expect("page");
        assert!(close(actual.target.width, 25.4));
        assert!(layout((10, 10), A4, false, 200.0, Fit::Contain).is_none());
    }
}
