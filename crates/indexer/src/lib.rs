//! Moteur d’analyse : inventaire des emplacements, lecture des contenus et
//! surveillance. Il lit les fichiers de l’utilisateur et n’en modifie aucun.

mod engine;
mod fsinfo;
mod meta;
pub mod ops;
mod service;

pub use engine::{Engine, Report, Scope};
pub use service::{Indexer, Phase, Status};
