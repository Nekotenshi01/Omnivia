//! Réglages de l’application. Une valeur inconnue ou invalide revient au défaut.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    Graphite,
    Verre,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Fr,
    En,
}

/// Laquelle de la date du fichier ou de celle du nom l’emporte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DatePriority {
    #[default]
    Embedded,
    Filename,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: Theme,
    pub style: Style,
    /// Teinte d’accent, de 0 à 359.
    pub accent_hue: u16,
    pub reduced_motion: bool,
    pub language: Language,
    /// Reconnaître une date écrite dans le nom des fichiers.
    pub date_from_name: bool,
    pub date_priority: DatePriority,
}

pub const DEFAULT_ACCENT_HUE: u16 = 268;

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            style: Style::default(),
            accent_hue: DEFAULT_ACCENT_HUE,
            reduced_motion: false,
            language: Language::default(),
            date_from_name: true,
            date_priority: DatePriority::default(),
        }
    }
}

impl Settings {
    /// Ramène les valeurs hors limites à leur défaut.
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        if self.accent_hue > 359 {
            self.accent_hue = DEFAULT_ACCENT_HUE;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teinte_hors_limites_remise_au_defaut() {
        let settings = Settings {
            accent_hue: 900,
            ..Settings::default()
        };
        assert_eq!(settings.sanitized().accent_hue, DEFAULT_ACCENT_HUE);
    }
}
