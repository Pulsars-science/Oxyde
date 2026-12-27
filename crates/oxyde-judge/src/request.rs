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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omitted_fields_take_safe_defaults() {
        let request: Request = serde_json::from_str(
            r#"{
                "language": "python",
                "source": "print(1)",
                "limits": { "cpu_ms": 200 },
                "tests": [{ "id": "a", "stdin": "", "expected": "1" }]
            }"#,
        )
        .unwrap();

        assert_eq!(request.limits.cpu_ms, 200);
        assert_eq!(request.limits.memory_mb, Limits::default().memory_mb);
        assert!(!request.tests[0].public);
    }

    #[test]
    fn mistakes_are_refused() {
        for json in [
            r#"{ "language": "cobol", "source": "", "tests": [] }"#,
            r#"{ "language": "python", "source": "" }"#,
            r#"{ "language": "python", "source": "", "tests": [], "limit": {} }"#,
            r#"{ "language": "python", "source": "", "tests": [], "limits": { "cpu": 1 } }"#,
            r#"{ "language": "python", "source": "", "tests": [], "limits": { "cpu_ms": -1 } }"#,
        ] {
            assert!(serde_json::from_str::<Request>(json).is_err(), "{json}");
        }
    }
}
