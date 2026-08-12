use std::path::PathBuf;

use directories::ProjectDirs;

use crate::error::TranscodeError;

fn project_dirs() -> Result<ProjectDirs, TranscodeError> {
    ProjectDirs::from("com", "vitrola", "Vitrola").ok_or_else(|| {
        TranscodeError::Io(std::io::Error::other(
            "no se pudo determinar el directorio de caché del usuario",
        ))
    })
}

/// `~/.cache/vitrola/transcode` (o el equivalente de la plataforma), creado
/// si todavía no existe.
pub fn cache_dir() -> Result<PathBuf, TranscodeError> {
    let dir = project_dirs()?.cache_dir().join("transcode");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Ruta de caché determinística: el mismo hash de origen + el mismo perfil
/// de destino (formato/bitrate) siempre resuelven al mismo archivo, para
/// que un envío futuro del mismo contenido al mismo tipo de dispositivo
/// reutilice la conversión ya hecha en vez de repetirla.
pub fn cache_path(
    source_hash: &str,
    target_format: &str,
    target_bitrate: Option<u32>,
) -> Result<PathBuf, TranscodeError> {
    let bitrate_part = target_bitrate.map(|b| format!("_{b}k")).unwrap_or_default();
    Ok(cache_dir()?.join(format!("{source_hash}{bitrate_part}.{target_format}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_hash_and_profile_yields_the_same_path() {
        let a = cache_path("abc123", "mp3", Some(192)).unwrap();
        let b = cache_path("abc123", "mp3", Some(192)).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn different_bitrate_yields_a_different_path() {
        let a = cache_path("abc123", "mp3", Some(192)).unwrap();
        let b = cache_path("abc123", "mp3", Some(320)).unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn different_format_yields_a_different_path() {
        let a = cache_path("abc123", "mp3", None).unwrap();
        let b = cache_path("abc123", "opus", None).unwrap();
        assert_ne!(a, b);
    }
}
