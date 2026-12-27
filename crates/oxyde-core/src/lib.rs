//! Noyau d'Oxyde, partagé par tous les services.
//!
//! Il décrit *comment* exécuter du code non fiable, sans rien savoir de la
//! raison de cette exécution. En particulier, il ignore tout des réponses
//! attendues d'un exercice.

pub mod execution;
pub mod limits;
pub mod program;
pub mod sandbox;
