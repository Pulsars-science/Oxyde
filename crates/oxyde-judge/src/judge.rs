//! Enchaînement complet d'une correction.

use oxyde_core::sandbox::{Build, Sandbox, SandboxError};

use crate::{
    policy::{InvalidRequest, Policy},
    report::{Report, TestReport},
    request::Request,
};

/// Correcteur appuyé sur une sandbox.
#[derive(Debug, Clone)]
pub struct Judge<S> {
    sandbox: S,
    policy: Policy,
}

impl<S: Sandbox> Judge<S> {
    /// Crée un correcteur.
    pub fn new(sandbox: S, policy: Policy) -> Self {
        Self { sandbox, policy }
    }

    /// Corrige une soumission.
    ///
    /// Tous les tests sont exécutés, même après un échec. Une panne de la
    /// sandbox interrompt la correction : un résultat partiel serait trompeur.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la demande est refusée. Rien n'est alors exécuté.
    pub fn judge(&self, request: &Request) -> Result<Report, InvalidRequest> {
        let limits = self.policy.check(request)?;

        let report = || -> Result<Report, SandboxError> {
            let artifact = match self.sandbox.build(&request.program())? {
                Build::Ready(artifact) => artifact,
                Build::Failed { diagnostics } => return Ok(Report::compile_error(&diagnostics)),
            };
            let tests = request
                .tests
                .iter()
                .map(|test| {
                    let execution = self
                        .sandbox
                        .run(&artifact, test.stdin.as_bytes(), &limits)?;
                    Ok(TestReport::new(test, &execution))
                })
                .collect::<Result<_, SandboxError>>()?;
            Ok(Report::from_tests(tests))
        };

        Ok(report().unwrap_or_else(Report::internal_error))
    }
}
