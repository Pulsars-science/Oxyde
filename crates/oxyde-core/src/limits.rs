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

impl Limits {
    /// Ramène chaque limite sous le plafond correspondant.
    #[must_use]
    pub fn clamped_to(self, ceiling: Self) -> Self {
        Self {
            cpu_ms: self.cpu_ms.min(ceiling.cpu_ms),
            wall_ms: self.wall_ms.min(ceiling.wall_ms),
            memory_mb: self.memory_mb.min(ceiling.memory_mb),
            processes: self.processes.min(ceiling.processes),
            output_kb: self.output_kb.min(ceiling.output_kb),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamping_lowers_only_what_exceeds_the_ceiling() {
        let requested = Limits {
            cpu_ms: 500,
            wall_ms: u64::MAX,
            memory_mb: u64::MAX,
            processes: u32::MAX,
            output_kb: 1,
        };

        let clamped = requested.clamped_to(Limits::default());

        assert_eq!(
            clamped,
            Limits {
                cpu_ms: 500,
                output_kb: 1,
                ..Limits::default()
            }
        );
    }
}
