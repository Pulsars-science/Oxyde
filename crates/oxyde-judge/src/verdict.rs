//! Verdicts rendus par le correcteur.

use serde::Serialize;

/// Verdict d'un test ou d'une soumission entière.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// La sortie correspond à la réponse attendue.
    Accepted,
    /// Le programme s'est bien terminé, mais sa sortie est fausse.
    WrongAnswer,
    /// Le programme n'a pas pu être compilé.
    CompileError,
    /// Le programme a planté ou renvoyé un code d'erreur.
    RuntimeError,
    /// Le temps accordé est dépassé.
    TimeLimit,
    /// La mémoire accordée est épuisée.
    MemoryLimit,
    /// La sortie est trop volumineuse.
    OutputLimit,
    /// Oxyde est en panne : la soumission n'est pas en cause.
    InternalError,
}
