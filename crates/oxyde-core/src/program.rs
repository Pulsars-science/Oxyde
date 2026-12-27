//! Programme soumis par un utilisateur.

use serde::{Deserialize, Serialize};

/// Langage dans lequel un programme est écrit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Language {
    /// Python 3.
    Python,
}

/// Code source non fiable, accompagné de son langage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Program {
    /// Langage du code source.
    pub language: Language,
    /// Code source, tel que reçu.
    pub source: String,
}
