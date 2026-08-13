use std::path::Path;
use std::process::Stdio;

use tokio::process::Command;

use crate::error::YoutubeError;

use super::{classify_ytdlp_stderr, run_with_timeout, PROBE_TIMEOUT};

/// Resuelve la URL directa (googlevideo.com) del mejor audio disponible de
/// `url`, sin descargar nada — pensado para "preoír" antes de decidir
/// bajarlo. La URL es firmada y expira en unas horas: no tiene sentido
/// cachearla, se resuelve de nuevo cada vez que el usuario le da play a la
/// vista previa. Reproducirla es responsabilidad del frontend (un
/// `<audio src=...>` nativo del WebView, verificado que no necesita headers
/// especiales para funcionar).
pub async fn resolve_audio_stream_url(ytdlp_binary: &Path, url: &str) -> Result<String, YoutubeError> {
    let mut cmd = Command::new(ytdlp_binary);
    cmd.stdin(Stdio::null());
    cmd.args(["-g", "-f", "bestaudio/best", "--no-warnings", url]);

    let output = run_with_timeout(cmd, PROBE_TIMEOUT).await?;

    if !output.status.success() {
        return Err(classify_ytdlp_stderr(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(str::to_string)
        .ok_or_else(|| YoutubeError::Parse("yt-dlp no devolvió una URL de stream".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn missing_ytdlp_binary_is_a_typed_error_not_a_panic() {
        let result = resolve_audio_stream_url(Path::new("/no/existe/yt-dlp-binario"), "https://example.com").await;
        assert!(matches!(result, Err(YoutubeError::YtdlpNotFound)));
    }
}
