//! Ressources accordées à une exécution.

use serde::{Deserialize, Serialize};

/// Ressources maximales d'une exécution.
///
/// Un champ absent du JSON prend sa valeur par défaut. Un champ inconnu est
/// refusé : une faute de frappe ne doit pas désactiver une limite en silence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    /// Temps processeur, en millisecondes.
    pub cpu_ms: u64,
    /// Temps réel, en millisecondes. Arrête les programmes qui dorment.
    pub wall_ms: u64,
    /// Mémoire, en mébioctets.
    pub memory_mb: u64,
    /// Nombre de processus et de threads simultanés.
    pub processes: u32,
    /// Taille de la sortie, en kibioctets.
    pub output_kb: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            cpu_ms: 1_000,
            wall_ms: 3_000,
            memory_mb: 128,
            processes: 16,
            output_kb: 64,
        }
    }
}
