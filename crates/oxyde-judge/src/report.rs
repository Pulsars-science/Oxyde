//! Rapport renvoyé au backend du site.

use oxyde_core::{execution::Execution, sandbox::SandboxError};
use serde::Serialize;

use crate::{request::TestCase, verdict::Verdict};

/// Résultat complet d'une correction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    /// Verdict de la soumission.
    pub verdict: Verdict,
    /// Résultat de chaque test. Vide si aucun verdict n'a pu être rendu.
    pub tests: Vec<TestReport>,
    /// Messages du compilateur, si la compilation a échoué.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compile_output: Option<String>,
    /// Panne à consigner dans les journaux. Jamais sérialisée, car elle peut
    /// décrire l'intérieur du serveur.
    #[serde(skip)]
    pub incident: Option<SandboxError>,
}

/// Résultat d'un test.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TestReport {
    /// Identifiant du test.
    pub id: String,
    /// Verdict du test.
    pub verdict: Verdict,
    /// Temps processeur consommé, en millisecondes.
    pub cpu_ms: u64,
    /// Sortie standard, pour un test public seulement.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stdout: Option<String>,
    /// Sortie d'erreur, pour un test public seulement.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stderr: Option<String>,
}

impl Report {
    /// Résume les tests exécutés.
    #[must_use]
    pub fn from_tests(tests: Vec<TestReport>) -> Self {
        Self {
            verdict: Verdict::summarize(tests.iter().map(|test| test.verdict)),
            tests,
            compile_output: None,
            incident: None,
        }
    }

    /// Signale un programme refusé par le compilateur.
    #[must_use]
    pub fn compile_error(diagnostics: &[u8]) -> Self {
        Self {
            verdict: Verdict::CompileError,
            tests: Vec::new(),
            compile_output: Some(lossy(diagnostics)),
            incident: None,
        }
    }

    /// Signale une panne d'Oxyde.
    #[must_use]
    pub fn internal_error(incident: SandboxError) -> Self {
        Self {
            verdict: Verdict::InternalError,
            tests: Vec::new(),
            compile_output: None,
            incident: Some(incident),
        }
    }
}

impl TestReport {
    /// Juge une exécution et ne garde que ce qui peut être montré.
    ///
    /// Un programme peut recopier son entrée dans ses sorties : celles d'un
    /// test privé sont donc supprimées, sortie d'erreur comprise.
    #[must_use]
    pub fn new(test: &TestCase, execution: &Execution) -> Self {
        let visible = |output: &[u8]| test.public.then(|| lossy(output));
        Self {
            id: test.id.clone(),
            verdict: Verdict::of_execution(execution, test.expected.as_bytes()),
            cpu_ms: execution.cpu_ms,
            stdout: visible(&execution.stdout),
            stderr: visible(&execution.stderr).filter(|stderr| !stderr.is_empty()),
        }
    }
}

fn lossy(output: &[u8]) -> String {
    String::from_utf8_lossy(output).into_owned()
}
