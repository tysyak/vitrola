use std::path::{Path, PathBuf};

/// Busca `cover.{jpg,jpeg,png}` (sin distinguir mayúsculas/minúsculas) en
/// `dir`, para evitar tener que extraer la portada incrustada del archivo
/// de audio en cada renderizado.
pub fn find_cover(dir: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let stem_is_cover = path
            .file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.eq_ignore_ascii_case("cover"));
        let ext_is_image = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png"));
        if stem_is_cover && ext_is_image {
            return Some(path);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_cover_jpg() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("cover.jpg"), b"fake-jpg").unwrap();
        assert_eq!(find_cover(dir.path()), Some(dir.path().join("cover.jpg")));
    }

    #[test]
    fn is_case_insensitive() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Cover.PNG"), b"fake-png").unwrap();
        assert_eq!(find_cover(dir.path()), Some(dir.path().join("Cover.PNG")));
    }

    #[test]
    fn returns_none_when_absent() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("track.flac"), b"audio").unwrap();
        assert_eq!(find_cover(dir.path()), None);
    }

    #[test]
    fn ignores_similarly_named_non_cover_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("cover-back.jpg"), b"x").unwrap();
        std::fs::write(dir.path().join("discover.png"), b"x").unwrap();
        assert_eq!(find_cover(dir.path()), None);
    }
}
