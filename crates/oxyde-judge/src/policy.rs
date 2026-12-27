//! Plafonds imposés par le serveur, quelle que soit la demande.

use std::{collections::HashSet, error::Error, fmt};

use oxyde_core::limits::Limits;

use crate::request::Request;

/// Plafonds du serveur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Policy {
    /// Limites maximales d'une exécution. Une demande supérieure est abaissée.
    pub max_limits: Limits,
    /// Nombre maximal de tests par demande.
    pub max_tests: usize,
    /// Taille maximale du code source, en octets.
    pub max_source_bytes: usize,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            max_limits: Limits {
                cpu_ms: 5_000,
                wall_ms: 10_000,
                memory_mb: 512,
                processes: 64,
                output_kb: 1_024,
            },
            max_tests: 100,
            max_source_bytes: 64 * 1_024,
        }
    }
}

/// Raison du refus d'une demande.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidRequest {
    /// La demande ne contient aucun test.
    NoTests,
    /// La demande contient trop de tests.
    TooManyTests,
    /// Le code source est trop long.
    SourceTooLarge,
    /// Une limite vaut zéro.
    ZeroLimit,
    /// Deux tests portent cet identifiant.
    DuplicateTestId(String),
}

impl fmt::Display for InvalidRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoTests => f.write_str("la demande ne contient aucun test"),
            Self::TooManyTests => f.write_str("la demande contient trop de tests"),
            Self::SourceTooLarge => f.write_str("le code source est trop long"),
            Self::ZeroLimit => f.write_str("une limite vaut zéro"),
            Self::DuplicateTestId(id) => write!(f, "identifiant de test en double : {id}"),
        }
    }
}

impl Error for InvalidRequest {}

impl Policy {
    /// Vérifie une demande et renvoie les limites à appliquer.
    ///
    /// # Errors
    ///
    /// Renvoie la première raison de refuser la demande.
    pub fn check(&self, request: &Request) -> Result<Limits, InvalidRequest> {
        // Sans test, aucun échec n'est possible : tout serait accepté.
        if request.tests.is_empty() {
            return Err(InvalidRequest::NoTests);
        }
        if request.tests.len() > self.max_tests {
            return Err(InvalidRequest::TooManyTests);
        }
        if request.source.len() > self.max_source_bytes {
            return Err(InvalidRequest::SourceTooLarge);
        }

        let mut ids = HashSet::new();
        if let Some(test) = request.tests.iter().find(|test| !ids.insert(&test.id)) {
            return Err(InvalidRequest::DuplicateTestId(test.id.clone()));
        }

        let limits = request.limits.clamped_to(self.max_limits);
        if limits.has_zero() {
            return Err(InvalidRequest::ZeroLimit);
        }
        Ok(limits)
    }
}

#[cfg(test)]
mod tests {
    use oxyde_core::program::Language;

    use super::*;
    use crate::request::TestCase;

    fn request(ids: &[&str]) -> Request {
        Request {
            language: Language::Python,
            source: "print(1)".into(),
            limits: Limits::default(),
            tests: ids
                .iter()
                .map(|&id| TestCase {
                    id: id.into(),
                    stdin: String::new(),
                    expected: "1".into(),
                    public: false,
                })
                .collect(),
        }
    }

    #[test]
    fn excessive_limits_are_lowered() {
        let mut request = request(&["a"]);
        request.limits.memory_mb = u64::MAX;

        let limits = Policy::default().check(&request).unwrap();

        assert_eq!(limits.memory_mb, Policy::default().max_limits.memory_mb);
        assert_eq!(limits.cpu_ms, request.limits.cpu_ms);
    }

    #[test]
    fn bounds_are_inclusive() {
        let policy = Policy {
            max_tests: 2,
            max_source_bytes: "print(1)".len(),
            ..Policy::default()
        };

        assert!(policy.check(&request(&["a", "b"])).is_ok());
        assert_eq!(
            policy.check(&request(&["a", "b", "c"])),
            Err(InvalidRequest::TooManyTests)
        );

        let mut long = request(&["a"]);
        long.source.push(' ');
        assert_eq!(policy.check(&long), Err(InvalidRequest::SourceTooLarge));
    }

    #[test]
    fn dangerous_or_ambiguous_requests_are_refused() {
        let policy = Policy::default();
        assert_eq!(policy.check(&request(&[])), Err(InvalidRequest::NoTests));
        assert_eq!(
            policy.check(&request(&["a", "b", "a"])),
            Err(InvalidRequest::DuplicateTestId("a".into()))
        );

        let mut unlimited = request(&["a"]);
        unlimited.limits.processes = 0;
        assert_eq!(policy.check(&unlimited), Err(InvalidRequest::ZeroLimit));
    }
}
