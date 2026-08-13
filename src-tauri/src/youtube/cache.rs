use std::path::PathBuf;

use directories::ProjectDirs;

use crate::error::YoutubeError;
use crate::path_router::config::expand_tilde;

fn project_dirs() -> Result<ProjectDirs, YoutubeError> {
    ProjectDirs::from("com", "vitrola", "Vitrola").ok_or_else(|| {
        YoutubeError::Io(std::io::Error::other(
            "no se pudo determinar el directorio de caché del usuario",
        ))
    })
}

/// `override_path` (module YouTube, configurable en Ajustes) es la carpeta
/// elegida por el usuario tal cual — sin agregarle un subdirectorio
/// `youtube` — porque si alguien la configuró a propósito espera que sus
/// descargas queden ahí directamente, no un nivel más adentro. Sin
/// `override_path`, cae al default de siempre: `~/.cache/vitrola/youtube`
/// (o el equivalente de la plataforma), espejo de
/// `transcode::cache::cache_dir`.
pub fn cache_dir(override_path: Option<&str>) -> Result<PathBuf, YoutubeError> {
    let dir = match override_path.map(str::trim).filter(|p| !p.is_empty()) {
        Some(path) => expand_tilde(path),
        None => project_dirs()?.cache_dir().join("youtube"),
    };
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Prefijo determinístico para la plantilla `-o` de yt-dlp: el mismo video +
/// modo + calidad siempre cae en el mismo archivo base, para no volver a
/// descargar algo ya cacheado.
pub fn download_output_template(
    override_path: Option<&str>,
    video_id: &str,
    mode: &str,
    quality: &str,
) -> Result<PathBuf, YoutubeError> {
    Ok(cache_dir(override_path)?.join(format!("{video_id}.{mode}.{quality}.%(ext)s")))
}

/// Ruta donde se guarda la miniatura descargada de un video ya bajado.
pub fn thumbnail_path(override_path: Option<&str>, video_id: &str) -> Result<PathBuf, YoutubeError> {
    Ok(cache_dir(override_path)?.join(format!("{video_id}.jpg")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_template_is_deterministic_per_video_mode_and_quality() {
        let a = download_output_template(None, "abc123", "audio", "best").unwrap();
        let b = download_output_template(None, "abc123", "audio", "best").unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn different_mode_yields_a_different_template() {
        let a = download_output_template(None, "abc123", "audio", "best").unwrap();
        let b = download_output_template(None, "abc123", "video", "best").unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn override_path_is_used_directly_without_an_extra_youtube_subdir() {
        let dir = tempfile::tempdir().unwrap();
        let override_path = dir.path().to_str().unwrap();
        let resolved = cache_dir(Some(override_path)).unwrap();
        assert_eq!(resolved, dir.path());
    }

    #[test]
    fn blank_override_falls_back_to_the_default_cache_dir() {
        let with_blank = cache_dir(Some("   ")).unwrap();
        let with_none = cache_dir(None).unwrap();
        assert_eq!(with_blank, with_none);
    }
}
