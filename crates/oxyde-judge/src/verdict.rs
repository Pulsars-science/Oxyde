//! Verdicts rendus par le correcteur.

use oxyde_core::execution::{Execution, Termination};
use serde::Serialize;

use crate::compare::outputs_match;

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

impl Verdict {
    /// Juge une exécution d'après la réponse attendue.
    ///
    /// La sortie n'est examinée que si le programme s'est terminé normalement :
    /// une bonne réponse suivie d'un plantage n'est pas acceptée.
    #[must_use]
    pub fn of_execution(execution: &Execution, expected: &[u8]) -> Self {
        match execution.termination {
            Termination::Exited(0) if outputs_match(&execution.stdout, expected) => Self::Accepted,
            Termination::Exited(0) => Self::WrongAnswer,
            Termination::Exited(_) | Termination::Signaled(_) => Self::RuntimeError,
            Termination::TimeLimit => Self::TimeLimit,
            Termination::MemoryLimit => Self::MemoryLimit,
            Termination::OutputLimit => Self::OutputLimit,
        }
    }

    /// Résume les verdicts des tests : le premier échec, ou `Accepted`.
    #[must_use]
    pub fn summarize(verdicts: impl IntoIterator<Item = Self>) -> Self {
        verdicts
            .into_iter()
            .find(|&verdict| verdict != Self::Accepted)
            .unwrap_or(Self::Accepted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verdict(termination: Termination, stdout: &str) -> Verdict {
        let execution = Execution {
            termination,
            stdout: stdout.into(),
            stderr: Vec::new(),
            cpu_ms: 1,
        };
        Verdict::of_execution(&execution, b"42\n")
    }

    #[test]
    fn a_clean_exit_is_judged_on_its_output() {
        assert_eq!(verdict(Termination::Exited(0), "42"), Verdict::Accepted);
        assert_eq!(verdict(Termination::Exited(0), "41"), Verdict::WrongAnswer);
    }

    #[test]
    fn a_right_answer_does_not_excuse_a_failure() {
        for (termination, expected) in [
            (Termination::Exited(1), Verdict::RuntimeError),
            (Termination::Signaled(11), Verdict::RuntimeError),
            (Termination::TimeLimit, Verdict::TimeLimit),
            (Termination::MemoryLimit, Verdict::MemoryLimit),
            (Termination::OutputLimit, Verdict::OutputLimit),
        ] {
            assert_eq!(verdict(termination, "42\n"), expected);
        }
    }

    #[test]
    fn the_summary_is_the_first_failure() {
        use Verdict::{Accepted, TimeLimit, WrongAnswer};

        assert_eq!(Verdict::summarize([Accepted, Accepted]), Accepted);
        assert_eq!(
            Verdict::summarize([Accepted, TimeLimit, WrongAnswer]),
            TimeLimit
        );
    }
}
