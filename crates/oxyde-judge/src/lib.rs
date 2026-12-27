//! Correction d'exercices d'algorithmique.
//!
//! Le correcteur confie le programme à une sandbox, puis compare lui-même la
//! sortie à la réponse attendue. Cette réponse ne quitte jamais ce crate.

pub mod compare;
pub mod judge;
pub mod policy;
pub mod report;
pub mod request;
pub mod verdict;
