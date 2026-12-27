//! Messages échangés entre l'hôte et la machine.
//!
//! Il n'y a ni réseau ni canal interactif : l'hôte écrit une tâche sur un
//! disque en lecture seule, la machine écrit son résultat sur un second
//! disque, que l'hôte lit une fois la machine éteinte.
//!
//! Format : longueur du message sur huit octets petit-boutistes, puis message
//! encodé avec `postcard`. Le reste du disque est ignoré.

use std::{
    error::Error,
    fmt,
    io::{self, Read},
};

use oxyde_core::{limits::Limits, program::Program};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

const HEADER_BYTES: usize = 8;

/// Travail confié à une machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Job {
    /// Programme non fiable à exécuter.
    pub program: Program,
    /// Entrée standard du programme.
    pub stdin: Vec<u8>,
    /// Limites à appliquer.
    pub limits: Limits,
}

/// Message illisible.
#[derive(Debug)]
pub enum ProtocolError {
    /// Le disque n'a pas pu être lu.
    Io(io::Error),
    /// Aucun message n'a été écrit.
    Empty,
    /// Le message annoncé dépasse la taille permise.
    TooLarge,
    /// Le contenu du message est invalide.
    Malformed(postcard::Error),
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "lecture impossible : {error}"),
            Self::Empty => f.write_str("aucun message"),
            Self::TooLarge => f.write_str("message trop long"),
            Self::Malformed(error) => write!(f, "message invalide : {error}"),
        }
    }
}

impl Error for ProtocolError {}

/// Encode un message, longueur comprise.
///
/// # Errors
///
/// Renvoie une erreur si `postcard` ne sait pas encoder le message.
pub fn encode(message: &impl Serialize) -> Result<Vec<u8>, ProtocolError> {
    let body = postcard::to_stdvec(message).map_err(ProtocolError::Malformed)?;
    let mut bytes = (body.len() as u64).to_le_bytes().to_vec();
    bytes.extend(body);
    Ok(bytes)
}

/// Lit un message d'au plus `max_bytes` octets.
///
/// Côté hôte, le disque lu a été écrit par une machine non fiable : la longueur
/// annoncée est vérifiée avant toute allocation.
///
/// # Errors
///
/// Renvoie une erreur si le message est absent, trop long ou invalide.
pub fn decode<T: DeserializeOwned>(
    mut disk: impl Read,
    max_bytes: usize,
) -> Result<T, ProtocolError> {
    let mut header = [0; HEADER_BYTES];
    disk.read_exact(&mut header).map_err(ProtocolError::Io)?;
    let length = match usize::try_from(u64::from_le_bytes(header)) {
        Ok(0) => return Err(ProtocolError::Empty),
        Ok(length) if length <= max_bytes => length,
        _ => return Err(ProtocolError::TooLarge),
    };
    let mut body = vec![0; length];
    disk.read_exact(&mut body).map_err(ProtocolError::Io)?;
    postcard::from_bytes(&body).map_err(ProtocolError::Malformed)
}

#[cfg(test)]
mod tests {
    use oxyde_core::program::Language;

    use super::*;

    fn job() -> Job {
        Job {
            program: Program {
                language: Language::Python,
                source: "print(1)".into(),
            },
            stdin: vec![0, 255],
            limits: Limits::default(),
        }
    }

    #[test]
    fn a_message_survives_the_trip_with_disk_padding() {
        let mut disk = encode(&job()).unwrap();
        disk.resize(4_096, 0);

        assert_eq!(decode::<Job>(&disk[..], 4_096).unwrap(), job());
    }

    #[test]
    fn hostile_disks_are_refused() {
        let blank = [0; 512];
        assert!(matches!(
            decode::<Job>(&blank[..], 512),
            Err(ProtocolError::Empty)
        ));

        let huge = [255; 512];
        assert!(matches!(
            decode::<Job>(&huge[..], 512),
            Err(ProtocolError::TooLarge)
        ));

        let mut garbage = [255; 512];
        garbage[..HEADER_BYTES].copy_from_slice(&100_u64.to_le_bytes());
        assert!(matches!(
            decode::<Job>(&garbage[..], 512),
            Err(ProtocolError::Malformed(_))
        ));

        let truncated = &encode(&job()).unwrap()[..20];
        assert!(matches!(
            decode::<Job>(truncated, 512),
            Err(ProtocolError::Io(_))
        ));
    }
}
