//! Demande de correction envoyée par le backend du site.

use oxyde_core::{
    limits::Limits,
    program::{Language, Program},
};
use serde::Deserialize;

/// Programme à corriger, avec ses limites et ses tests.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    /// Langage du programme.
    pub language: Language,
    /// Code source non fiable.
    pub source: String,
    /// Limites souhaitées pour chaque test.
    #[serde(default)]
    pub limits: Limits,
    /// Tests, dans leur ordre d'exécution.
    pub tests: Vec<TestCase>,
}

/// Test d'un exercice.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestCase {
    /// Identifiant, unique dans la demande.
    pub id: String,
    /// Entrée standard fournie au programme.
    pub stdin: String,
    /// Réponse attendue. Ne doit jamais entrer dans la sandbox.
    pub expected: String,
    /// Autorise à montrer la sortie du programme. Privé par défaut.
    #[serde(default)]
    pub public: bool,
}

impl Request {
    /// Extrait la seule partie de la demande destinée à la sandbox.
    #[must_use]
    pub fn program(&self) -> Program {
        Program {
            language: self.language,
            source: self.source.clone(),
        }
    }
}
