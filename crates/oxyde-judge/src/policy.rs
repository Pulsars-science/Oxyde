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
