/// Caracteres ilegales en nombres de archivo/directorio (ver CLAUDE.md
/// módulo 9): `/ \ : * ? " < > |`.
const ILLEGAL_CHARS: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|'];

/// Limpia un único segmento de ruta (sin `/` de por medio).
pub fn sanitize_segment(segment: &str) -> String {
    segment
        .chars()
        .filter(|c| !ILLEGAL_CHARS.contains(c))
        .collect::<String>()
        .trim()
        .to_string()
}

/// Sanea una ruta ya renderizada por una plantilla, **por segmento**: se
/// separa primero por los `/` literales que la propia plantilla insertó a
/// propósito como separadores de directorio, se limpia cada segmento por
/// separado, y se vuelve a unir. Sanear la ruta completa ya unida borraría
/// esos separadores intencionales.
pub fn sanitize_path(rendered: &str) -> String {
    rendered
        .split('/')
        .map(sanitize_segment)
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_illegal_characters_from_a_segment() {
        assert_eq!(sanitize_segment("AC/DC: Back in Black?"), "ACDC Back in Black");
    }

    #[test]
    fn preserves_intentional_directory_separators() {
        let rendered = "Pink Floyd/The Wall/01. Pink Floyd - Another Brick";
        assert_eq!(
            sanitize_path(rendered),
            "Pink Floyd/The Wall/01. Pink Floyd - Another Brick"
        );
    }

    #[test]
    fn removes_illegal_chars_within_segments_without_eating_separators() {
        // Los `/` de este input representan separadores ya insertados por la
        // plantilla (p. ej. artista/álbum/pista); sanitize_path no puede ni
        // debe intentar distinguir un `/` de plantilla de uno embebido en un
        // dato — esa distinción se resuelve antes, saneando cada valor en
        // template::build_map previo a la sustitución.
        let rendered = "AC?DC/Back: In Black/01. Track*Name";
        assert_eq!(sanitize_path(rendered), "ACDC/Back In Black/01. TrackName");
    }

    #[test]
    fn trims_whitespace_left_by_removed_characters() {
        assert_eq!(sanitize_segment("Track: "), "Track");
        assert_eq!(sanitize_segment(" : Track"), "Track");
    }
}
