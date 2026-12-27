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

#[cfg(test)]
mod tests {
    use super::outputs_match;

    #[test]
    fn invisible_differences_are_ignored() {
        for actual in ["1\n2\n", "1\n2", "1 \n2\t\n", "1\r\n2\r\n", "1\n2\n\n \n"] {
            assert!(outputs_match(actual.as_bytes(), b"1\n2\n"), "{actual:?}");
        }
    }

    #[test]
    fn visible_differences_are_refused() {
        for actual in ["", "1", "1 2", "12", " 1\n2", "1\n\n2", "2\n1", "1\n2\n3"] {
            assert!(!outputs_match(actual.as_bytes(), b"1\n2\n"), "{actual:?}");
        }
    }

    #[test]
    fn blank_output_matches_empty_answer() {
        assert!(outputs_match(b" \n\n", b""));
    }

    #[test]
    fn invalid_utf8_is_compared_as_bytes() {
        assert!(outputs_match(b"\xff\n", b"\xff"));
        assert!(!outputs_match(b"\xff", b"\xfe"));
    }
}
