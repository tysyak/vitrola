//! Caché en disco de carátulas de MPD (espejo de `youtube::cache`):
//! `~/.cache/vitrola/mpd-art/`, ya cubierto por el scope
//! `$HOME/.cache/vitrola/**` de `tauri.conf.json` sin tocar esa config.

use std::path::PathBuf;

use directories::ProjectDirs;

use crate::error::MpdError;

fn project_dirs() -> Result<ProjectDirs, MpdError> {
    ProjectDirs::from("com", "vitrola", "Vitrola").ok_or_else(|| {
        MpdError::Io(std::io::Error::other(
            "no se pudo determinar el directorio de caché del usuario",
        ))
    })
}

fn cache_dir() -> Result<PathBuf, MpdError> {
    let dir = project_dirs()?.cache_dir().join("mpd-art");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Incluir host/puerto en la clave evita que cambiar de servidor MPD
/// reutilice por error la carátula cacheada de otro server con el mismo
/// `uri` relativo.
fn art_key(host: &str, port: u16, uri: &str) -> String {
    blake3::hash(format!("{host}:{port}/{uri}").as_bytes()).to_hex().to_string()
}

fn extension_for_mime(mime: &str) -> &'static str {
    match mime {
        "image/png" => "png",
        "image/jpeg" | "image/jpg" => "jpg",
        "image/webp" => "webp",
        _ => "bin",
    }
}

/// No se conoce el mime de antemano sin haber pedido la carátula al menos
/// una vez, así que se prueban las extensiones que `write_art` puede haber
/// usado.
pub fn find_cached(host: &str, port: u16, uri: &str) -> Result<Option<PathBuf>, MpdError> {
    let dir = cache_dir()?;
    let key = art_key(host, port, uri);
    for ext in ["png", "jpg", "webp", "bin"] {
        let path = dir.join(format!("{key}.{ext}"));
        if path.exists() {
            return Ok(Some(path));
        }
    }
    Ok(None)
}

pub fn write_art(host: &str, port: u16, uri: &str, mime: &str, bytes: &[u8]) -> Result<PathBuf, MpdError> {
    let dir = cache_dir()?;
    let key = art_key(host, port, uri);
    let path = dir.join(format!("{key}.{}", extension_for_mime(mime)));
    std::fs::write(&path, bytes)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn different_hosts_yield_different_keys_for_the_same_uri() {
        assert_ne!(art_key("a.local", 6600, "song.flac"), art_key("b.local", 6600, "song.flac"));
    }

    #[test]
    fn different_ports_yield_different_keys_for_the_same_uri() {
        assert_ne!(art_key("localhost", 6600, "song.flac"), art_key("localhost", 6601, "song.flac"));
    }

    #[test]
    fn same_host_port_and_uri_yield_the_same_key() {
        assert_eq!(art_key("localhost", 6600, "song.flac"), art_key("localhost", 6600, "song.flac"));
    }

    #[test]
    fn extension_defaults_to_bin_for_unknown_mime_types() {
        assert_eq!(extension_for_mime("application/octet-stream"), "bin");
        assert_eq!(extension_for_mime("image/png"), "png");
        assert_eq!(extension_for_mime("image/jpeg"), "jpg");
    }

    #[test]
    fn find_cached_returns_none_when_nothing_was_written() {
        // Usa una clave "aleatoria" (nombre de host improbable) para no
        // pisar una carátula real que ya exista en el caché del sistema.
        assert!(find_cached("test-host-inexistente.invalid", 1, "nada.flac").unwrap().is_none());
    }
}
