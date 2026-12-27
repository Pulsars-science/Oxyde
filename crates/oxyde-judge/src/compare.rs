//! Comparaison de la sortie d'un programme avec la réponse attendue.

/// Indique si deux sorties sont équivalentes.
///
/// Les espaces en fin de ligne et les lignes vides finales sont ignorés, car
/// ils sont invisibles pour l'auteur du programme. Tout le reste compte, y
/// compris les espaces en début de ligne et les lignes vides intermédiaires.
#[must_use]
pub fn outputs_match(actual: &[u8], expected: &[u8]) -> bool {
    normalized_lines(actual).eq(normalized_lines(expected))
}

fn normalized_lines(output: &[u8]) -> impl Iterator<Item = &[u8]> {
    output
        .trim_ascii_end()
        .split(|&byte| byte == b'\n')
        .map(<[u8]>::trim_ascii_end)
}
