//! Résultat brut d'une exécution, sans jugement sur sa justesse.

use serde::{Deserialize, Serialize};

/// Raison de la fin d'un programme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Termination {
    /// Le programme s'est terminé seul, avec ce code de sortie.
    Exited(i32),
    /// Le programme a été tué par ce signal, sans dépassement de limite connu.
    Signaled(i32),
    /// Le temps processeur ou le temps réel est dépassé.
    TimeLimit,
    /// La mémoire est épuisée.
    MemoryLimit,
    /// La sortie est trop volumineuse.
    OutputLimit,
}

/// Ce que la sandbox a observé pendant une exécution.
///
/// Les sorties sont des octets : rien ne garantit qu'un programme non fiable
/// produise de l'UTF-8 valide.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Execution {
    /// Raison de la fin du programme.
    pub termination: Termination,
    /// Sortie standard, bornée par la limite de sortie.
    pub stdout: Vec<u8>,
    /// Sortie d'erreur, bornée par la limite de sortie.
    pub stderr: Vec<u8>,
    /// Temps processeur consommé, en millisecondes.
    pub cpu_ms: u64,
}
