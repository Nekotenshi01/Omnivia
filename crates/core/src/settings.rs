//! Réglages de l’application. Une valeur inconnue ou invalide revient au défaut.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

/// Couleur d’accent, écrite `#rrggbb`. Une valeur illisible revient au défaut
/// sans faire perdre les autres réglages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Written", into = "String")]
pub struct Accent(u32);

impl Default for Accent {
    /// Celui de `ui/app.css`.
    fn default() -> Self {
        Self(0x0037ff)
    }
}

/// Ce que la base contient : un texte, ou n’importe quoi d’autre si elle est abîmée.
#[derive(Deserialize)]
#[serde(untagged)]
enum Written {
    Text(String),
    Other(serde::de::IgnoredAny),
}

impl From<Written> for Accent {
    fn from(written: Written) -> Self {
        match written {
            Written::Text(text) => text.into(),
            Written::Other(_) => Self::default(),
        }
    }
}

impl From<String> for Accent {
    fn from(text: String) -> Self {
        text.strip_prefix('#')
            .filter(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
            .map_or_else(Self::default, Self)
    }
}

impl From<Accent> for String {
    fn from(accent: Accent) -> Self {
        format!("#{:06x}", accent.0)
    }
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
    pub accent: Accent,
    pub reduced_motion: bool,
    pub language: Language,
    /// Reconnaître une date écrite dans le nom des fichiers.
    pub date_from_name: bool,
    pub date_priority: DatePriority,
    /// Prévenir, avec un son, quand l’analyse est finie.
    pub analysis_notice: bool,
    /// Lancé par Windows à la connexion, Omnivia n’ouvre pas sa fenêtre.
    pub start_minimized: bool,
    /// Fermer la fenêtre ne quitte pas, même sans musique.
    pub keep_running: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            accent: Accent::default(),
            reduced_motion: false,
            language: Language::default(),
            date_from_name: true,
            date_priority: DatePriority::default(),
            analysis_notice: true,
            start_minimized: false,
            keep_running: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accent_illisible_remis_au_defaut_sans_perdre_le_reste() {
        for wrong in [
            r#""""#,
            r#""0037ff""#,
            r##""#12345""##,
            r##""#12345g""##,
            r##""#+12345""##,
            r#""red""#,
            "null",
            "12",
            "{}",
        ] {
            let json = format!(r#"{{"theme":"light","accent":{wrong}}}"#);
            let settings: Settings = serde_json::from_str(&json).expect("réglages");
            assert_eq!(settings.accent, Accent::default(), "{wrong}");
            assert_eq!(settings.theme, Theme::Light);
        }
    }

    #[test]
    fn accent_garde_apres_ecriture() {
        let settings = Settings {
            accent: Accent::from("#F2B632".to_owned()),
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).expect("écriture");
        assert!(json.contains(r##""accent":"#f2b632""##), "{json}");
        assert_eq!(
            serde_json::from_str::<Settings>(&json).expect("relecture"),
            settings
        );
    }

    #[test]
    fn reglages_de_la_version_1_repris() {
        let old = r#"{"theme":"light","style":"verre","accentHue":215,"reducedMotion":true,"language":"en","dateFromName":false,"datePriority":"filename"}"#;
        let settings: Settings = serde_json::from_str(old).expect("version 1");
        let expected = Settings {
            theme: Theme::Light,
            accent: Accent::default(),
            reduced_motion: true,
            language: Language::En,
            date_from_name: false,
            date_priority: DatePriority::Filename,
            analysis_notice: true,
            start_minimized: false,
            keep_running: false,
        };
        assert_eq!(settings, expected);
    }
}
