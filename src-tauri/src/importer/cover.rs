use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use lofty::picture::MimeType;
use lofty::tag::Tag;

use crate::error::ImporterError;

fn project_dirs() -> Result<ProjectDirs, ImporterError> {
    ProjectDirs::from("com", "vitrola", "Vitrola").ok_or_else(|| {
        ImporterError::Io(std::io::Error::other(
            "no se pudo determinar el directorio de caché del usuario",
        ))
    })
}

/// `~/.cache/vitrola/covers` (o el equivalente de la plataforma), creado si
/// todavía no existe. Portadas extraídas de metadatos embebidos (ver
/// [`cache_embedded_cover`]) se guardan aquí para no tener que releer los
/// tags de un archivo de audio en cada importación futura.
pub fn cache_dir() -> Result<PathBuf, ImporterError> {
    let dir = project_dirs()?.cache_dir().join("covers");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Primera portada embebida en los tags ya leídos de una pista, si hay
/// alguna — fallback para cuando el álbum no tiene un `cover.{jpg,png}`
/// junto a los archivos de audio.
pub fn embedded_picture(tag: &Tag) -> Option<(Vec<u8>, MimeType)> {
    tag.pictures()
        .first()
        .map(|p| (p.data().to_vec(), p.mime_type().cloned().unwrap_or(MimeType::Jpeg)))
}

/// Guarda `data` en la caché de portadas, indexada por el hash de su
/// contenido: portadas idénticas entre pistas o álbumes distintos comparten
/// un solo archivo en disco y nunca se vuelven a escribir. Devuelve la ruta
/// ya existente si el archivo ya estaba cacheado de una corrida anterior.
pub fn cache_embedded_cover(data: &[u8], mime: &MimeType) -> Result<PathBuf, ImporterError> {
    let ext = mime.ext().unwrap_or("jpg");
    let path = cache_dir()?.join(format!("{}.{ext}", blake3::hash(data).to_hex()));
    if !path.exists() {
        std::fs::write(&path, data)?;
    }
    Ok(path)
}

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
    fn cache_embedded_cover_writes_the_exact_bytes() {
        let data = b"fake-jpeg-bytes";
        let path = cache_embedded_cover(data, &MimeType::Jpeg).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), data);
        assert_eq!(path.extension().and_then(|e| e.to_str()), Some("jpg"));
    }

    #[test]
    fn cache_embedded_cover_is_content_addressed() {
        // Mismos bytes -> misma ruta (aunque vengan de pistas/álbumes
        // distintos), sin volver a escribir el archivo.
        let a = cache_embedded_cover(b"same-cover", &MimeType::Png).unwrap();
        let b = cache_embedded_cover(b"same-cover", &MimeType::Png).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn cache_embedded_cover_differs_for_different_content() {
        let a = cache_embedded_cover(b"cover-one", &MimeType::Jpeg).unwrap();
        let b = cache_embedded_cover(b"cover-two", &MimeType::Jpeg).unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn ignores_similarly_named_non_cover_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("cover-back.jpg"), b"x").unwrap();
        std::fs::write(dir.path().join("discover.png"), b"x").unwrap();
        assert_eq!(find_cover(dir.path()), None);
    }
}
