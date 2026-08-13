use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::PathRouterError;

const DEFAULT_CONFIG_TOML: &str = include_str!("../../config/default_config.toml");

fn default_ytdlp_binary() -> String {
    "yt-dlp".to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PathsConfig {
    pub download_base_path: String,
    pub path_binary_ffmpeg: String,
    /// Añadido después del primer lanzamiento de la app: un `config.toml`
    /// guardado en disco antes de esta versión no lo tiene, y sin este
    /// default esa config dejaría de poder cargarse (`PathRouterError::TomlDe`)
    /// en vez de simplemente asumir el binario del `PATH`.
    #[serde(default = "default_ytdlp_binary")]
    pub path_binary_ytdlp: String,
    /// `None` (el default) = usa la caché del sistema
    /// (`~/.cache/vitrola/youtube`, ver `youtube::cache`). Igual que
    /// `path_binary_ytdlp`, un `config.toml` guardado antes de que este
    /// campo existiera no lo tiene, así que también necesita un default
    /// explícito para no romper la carga de configs viejas.
    #[serde(default)]
    pub youtube_download_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplatesConfig {
    pub format_album: String,
    pub format_track: String,
    pub format_playlist: String,
    pub format_mix: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DelimitersConfig {
    pub filename_delimiter_artist: String,
    pub filename_delimiter_album_artist: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfig {
    pub paths: PathsConfig,
    pub templates: TemplatesConfig,
    pub delimiters: DelimitersConfig,
}

impl AppConfig {
    /// Config embebida en el binario; se usa como valor por defecto y como
    /// contenido inicial escrito la primera vez que la app arranca.
    pub fn defaults() -> Self {
        toml::from_str(DEFAULT_CONFIG_TOML).expect("config/default_config.toml embebido debe ser TOML válido")
    }

    /// Carga `config.toml` desde `path`; si no existe todavía, lo crea con
    /// los valores por defecto (primer arranque de la app).
    pub fn load_or_create(path: &Path) -> Result<Self, PathRouterError> {
        if !path.exists() {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(path, DEFAULT_CONFIG_TOML)?;
            return Ok(Self::defaults());
        }
        let contents = std::fs::read_to_string(path)?;
        let cfg: AppConfig = toml::from_str(&contents)?;
        Ok(cfg)
    }

    /// Escritura atómica (archivo temporal + rename) para no dejar un
    /// `config.toml` a medio escribir si la app se cierra a mitad de guardado.
    pub fn save(&self, path: &Path) -> Result<(), PathRouterError> {
        let serialized = toml::to_string_pretty(self)?;
        let tmp_path = path.with_extension("toml.tmp");
        std::fs::write(&tmp_path, serialized)?;
        std::fs::rename(&tmp_path, path)?;
        Ok(())
    }

    pub fn download_base_path_expanded(&self) -> PathBuf {
        expand_tilde(&self.paths.download_base_path)
    }
}

/// `toml`/`serde` no expanden `~`; se resuelve a mano contra el home real
/// del usuario (vía `directories`), ya que ningún crate del stack lo cubre.
/// `pub(crate)` porque `youtube::cache` también la necesita para la ruta de
/// descargas configurable.
pub(crate) fn expand_tilde(path: &str) -> PathBuf {
    let home = directories::UserDirs::new().map(|u| u.home_dir().to_path_buf());
    match (path, home) {
        ("~", Some(home)) => home,
        (p, Some(home)) => match p.strip_prefix("~/") {
            Some(rest) => home.join(rest),
            None => PathBuf::from(p),
        },
        (p, None) => PathBuf::from(p),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse_and_match_spec_placeholders() {
        let cfg = AppConfig::defaults();
        assert!(cfg.templates.format_album.contains("{album_artist}"));
        assert!(cfg.templates.format_track.contains("{track_title}"));
        assert!(cfg.templates.format_playlist.contains("{playlist_name}"));
        assert!(cfg.templates.format_mix.contains("{mix_name}"));
        assert_eq!(cfg.delimiters.filename_delimiter_artist, ", ");
    }

    #[test]
    fn a_config_saved_before_path_binary_ytdlp_existed_still_loads() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(
            &path,
            r#"
[paths]
download_base_path = "~/Music/Vitrola"
path_binary_ffmpeg = "ffmpeg"

[templates]
format_album = "{album_artist}/{album_title}"
format_track = "Tracks/{artist_name} - {track_title}"
format_playlist = "Playlists/{playlist_name}/{list_pos}"
format_mix = "Mix/{mix_name}"

[delimiters]
filename_delimiter_artist = ", "
filename_delimiter_album_artist = ", "
"#,
        )
        .unwrap();

        let cfg = AppConfig::load_or_create(&path).unwrap();
        assert_eq!(cfg.paths.path_binary_ytdlp, "yt-dlp");
        assert_eq!(cfg.paths.youtube_download_path, None);
    }

    #[test]
    fn load_or_create_writes_defaults_on_first_run() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("config.toml");
        assert!(!path.exists());

        let cfg = AppConfig::load_or_create(&path).unwrap();
        assert!(path.exists());
        assert_eq!(cfg, AppConfig::defaults());
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let mut cfg = AppConfig::defaults();
        cfg.paths.download_base_path = "/tmp/otra-ruta".into();
        cfg.save(&path).unwrap();

        let reloaded = AppConfig::load_or_create(&path).unwrap();
        assert_eq!(reloaded.paths.download_base_path, "/tmp/otra-ruta");
    }

    #[test]
    fn invalid_toml_is_a_path_router_error_not_a_panic() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "esto no es toml válido [[[").unwrap();
        assert!(AppConfig::load_or_create(&path).is_err());
    }

    #[test]
    fn expand_tilde_resolves_home_relative_paths() {
        let expanded = expand_tilde("~/Music/Vitrola");
        assert!(expanded.is_absolute());
        assert!(expanded.ends_with("Music/Vitrola"));
    }

    #[test]
    fn expand_tilde_leaves_absolute_paths_untouched() {
        assert_eq!(expand_tilde("/data/music"), PathBuf::from("/data/music"));
    }
}
