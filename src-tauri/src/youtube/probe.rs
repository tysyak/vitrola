use std::path::Path;
use std::process::Stdio;

use serde::{Deserialize, Serialize};
use tokio::process::Command;

use crate::error::YoutubeError;

use super::{classify_ytdlp_stderr, run_with_timeout, PROBE_TIMEOUT};

/// Metadata mínima de un video de YouTube, ya sea suelto o como entrada de
/// una lista. `thumbnail_url` es remota a propósito en esta etapa (solo se
/// descarga a caché local si el usuario decide bajar el video, ver
/// `download.rs`): esto permite pintar la miniatura en el picker sin
/// esperar ninguna descarga.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YoutubeVideoInfo {
    pub video_id: String,
    pub title: String,
    pub uploader: Option<String>,
    pub duration_seconds: Option<i64>,
    pub thumbnail_url: Option<String>,
    /// Keywords que el creador le puso al video. Vacío para las entradas de
    /// una lista (yt-dlp las resuelve "flat", sin esta info) — solo un
    /// video suelto (o el re-probe puntual que hace `download_track` para
    /// completarlas) las trae.
    pub tags: Vec<String>,
}

/// Resultado de analizar una URL (module YouTube): puede ser un solo video
/// o una lista, distinguidos por el `_type` que ya reporta yt-dlp.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum YoutubeProbeResult {
    Video(YoutubeVideoInfo),
    Playlist {
        title: String,
        entries: Vec<YoutubeVideoInfo>,
    },
}

#[derive(Debug, Deserialize)]
struct RawThumbnail {
    url: String,
    #[serde(default)]
    width: Option<i64>,
    #[serde(default)]
    height: Option<i64>,
}

#[derive(Debug, Default, Deserialize)]
struct RawInfo {
    #[serde(rename = "_type", default)]
    kind: Option<String>,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    uploader: Option<String>,
    #[serde(default)]
    channel: Option<String>,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    thumbnail: Option<String>,
    #[serde(default)]
    thumbnails: Vec<RawThumbnail>,
    #[serde(default)]
    entries: Vec<RawInfo>,
    #[serde(default)]
    tags: Vec<String>,
}

/// La mayor de `thumbnails` (yt-dlp las suele listar de menor a mayor, pero
/// no lo garantiza para todos los extractores) o `thumbnail` como fallback.
fn best_thumbnail(info: &RawInfo) -> Option<String> {
    info.thumbnails
        .iter()
        .max_by_key(|t| t.width.unwrap_or(0) * t.height.unwrap_or(0))
        .map(|t| t.url.clone())
        .or_else(|| info.thumbnail.clone())
}

fn into_video_info(info: RawInfo) -> Result<YoutubeVideoInfo, YoutubeError> {
    let thumbnail_url = best_thumbnail(&info);
    Ok(YoutubeVideoInfo {
        video_id: info
            .id
            .ok_or_else(|| YoutubeError::Parse("falta 'id' en la respuesta de yt-dlp".into()))?,
        title: info
            .title
            .ok_or_else(|| YoutubeError::Parse("falta 'title' en la respuesta de yt-dlp".into()))?,
        uploader: info.uploader.or(info.channel),
        duration_seconds: info.duration.map(|d| d.round() as i64),
        thumbnail_url,
        tags: info.tags,
    })
}

/// Analiza `url` con `yt-dlp -J --flat-playlist`: no descarga nada, solo
/// resuelve si es un video suelto o una lista y, en ese segundo caso, lista
/// sus entradas (id/título/duración/miniatura) sin resolver los formatos de
/// cada una — eso se hace recién al descargar (module YouTube).
pub async fn probe_url(ytdlp_binary: &Path, url: &str) -> Result<YoutubeProbeResult, YoutubeError> {
    let mut cmd = Command::new(ytdlp_binary);
    cmd.stdin(Stdio::null());
    // Tope de entradas: una lista "Mix"/"Radio" autogenerada por YouTube
    // (URLs con `list=RD...`) se extiende indefinidamente — sin este tope,
    // `--flat-playlist` puede tardar minutos o quedarse resolviendo entradas
    // sin parar en vez de las pocas que hacen falta para el picker. No
    // afecta a un video suelto (yt-dlp lo ignora fuera de un contexto de
    // lista).
    cmd.args([
        "-J",
        "--flat-playlist",
        "--no-warnings",
        "--playlist-items",
        "1:200",
        url,
    ]);

    let output = run_with_timeout(cmd, PROBE_TIMEOUT).await?;

    if !output.status.success() {
        return Err(classify_ytdlp_stderr(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }

    let raw: RawInfo = serde_json::from_slice(&output.stdout)
        .map_err(|e| YoutubeError::Parse(e.to_string()))?;

    match raw.kind.as_deref() {
        Some("playlist") => {
            let title = raw
                .title
                .clone()
                .unwrap_or_else(|| "Lista de YouTube".to_string());
            let entries = raw
                .entries
                .into_iter()
                .map(into_video_info)
                .collect::<Result<Vec<_>, _>>()?;
            Ok(YoutubeProbeResult::Playlist { title, entries })
        }
        _ => Ok(YoutubeProbeResult::Video(into_video_info(raw)?)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn missing_ytdlp_binary_is_a_typed_error_not_a_panic() {
        let result = probe_url(Path::new("/no/existe/yt-dlp-binario"), "https://example.com").await;
        assert!(matches!(result, Err(YoutubeError::YtdlpNotFound)));
    }

    #[test]
    fn parses_a_single_video_response() {
        let raw = RawInfo {
            kind: Some("video".to_string()),
            id: Some("abc123".to_string()),
            title: Some("Un video".to_string()),
            uploader: Some("Alguien".to_string()),
            channel: None,
            duration: Some(213.7),
            thumbnail: Some("https://example.com/thumb.jpg".to_string()),
            thumbnails: Vec::new(),
            entries: Vec::new(),
            ..Default::default()
        };
        let info = into_video_info(raw).unwrap();
        assert_eq!(info.video_id, "abc123");
        assert_eq!(info.duration_seconds, Some(214));
        assert_eq!(info.thumbnail_url.as_deref(), Some("https://example.com/thumb.jpg"));
    }

    #[test]
    fn picks_the_largest_thumbnail_when_several_are_listed() {
        let raw = RawInfo {
            kind: Some("video".to_string()),
            id: Some("abc123".to_string()),
            title: Some("Un video".to_string()),
            uploader: None,
            channel: Some("Canal".to_string()),
            duration: None,
            thumbnail: None,
            thumbnails: vec![
                RawThumbnail { url: "small.jpg".into(), width: Some(10), height: Some(10) },
                RawThumbnail { url: "big.jpg".into(), width: Some(200), height: Some(200) },
            ],
            entries: Vec::new(),
            ..Default::default()
        };
        let info = into_video_info(raw).unwrap();
        assert_eq!(info.uploader.as_deref(), Some("Canal"));
        assert_eq!(info.thumbnail_url.as_deref(), Some("big.jpg"));
    }

    #[test]
    fn missing_required_fields_is_a_parse_error_not_a_panic() {
        let raw = RawInfo {
            kind: Some("video".to_string()),
            id: None,
            title: Some("Un video".to_string()),
            uploader: None,
            channel: None,
            duration: None,
            thumbnail: None,
            thumbnails: Vec::new(),
            entries: Vec::new(),
            ..Default::default()
        };
        assert!(matches!(into_video_info(raw), Err(YoutubeError::Parse(_))));
    }

    #[test]
    fn classifies_removed_video_stderr_as_video_unavailable() {
        let err = classify_ytdlp_stderr("ERROR: [youtube] abc123: Video unavailable".to_string());
        assert!(matches!(err, YoutubeError::VideoUnavailable));
    }

    #[test]
    fn classifies_other_failures_as_generic_ytdlp_failed() {
        let err = classify_ytdlp_stderr("ERROR: [youtube] abc123: Unable to download webpage".to_string());
        assert!(matches!(err, YoutubeError::YtdlpFailed(_)));
    }
}
