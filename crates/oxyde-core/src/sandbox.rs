//! Contrat que doit respecter tout moteur d'isolation.

use std::{error::Error, fmt};

use crate::{execution::Execution, limits::Limits, program::Program};

/// Panne de la sandbox elle-même.
///
/// À ne pas confondre avec l'échec du programme exécuté, qui est un résultat
/// normal décrit par [`Execution`]. Le message est destiné aux journaux du
/// serveur, jamais à l'utilisateur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxError(String);

impl SandboxError {
    /// Crée une erreur à partir d'un message destiné aux journaux.
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for SandboxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "panne de la sandbox : {}", self.0)
    }
}

impl Error for SandboxError {}

/// Résultat de la préparation d'un programme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Build<A> {
    /// Le programme est prêt à être exécuté.
    Ready(A),
    /// Le compilateur a refusé le programme.
    Failed {
        /// Messages du compilateur, à montrer à l'auteur du programme.
        diagnostics: Vec<u8>,
    },
}

/// Moteur capable d'exécuter du code non fiable en l'isolant de l'hôte.
///
/// Les signatures ne laissent aucune place à la réponse attendue d'un test :
/// une implémentation ne peut donc pas la divulguer au programme.
pub trait Sandbox {
    /// Programme préparé, réutilisable pour plusieurs exécutions.
    type Artifact;

    /// Prépare un programme, en isolant aussi le compilateur.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la sandbox tombe en panne. Un programme refusé
    /// par le compilateur donne [`Build::Failed`].
    fn build(&self, program: &Program) -> Result<Build<Self::Artifact>, SandboxError>;

    /// Exécute un programme préparé dans une machine neuve.
    ///
    /// La machine doit être détruite avant le retour de la fonction, quelle
    /// que soit l'issue.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la sandbox tombe en panne.
    fn run(
        &self,
        artifact: &Self::Artifact,
        stdin: &[u8],
        limits: &Limits,
    ) -> Result<Execution, SandboxError>;
}
