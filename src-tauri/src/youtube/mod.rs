//! Sección de YouTube: analizar una URL (video o lista), elegir modo
//! (audio/video) y calidad, y descargar a una caché local vía `yt-dlp`
//! (mismo criterio de "descargar antes de reproducir" que
//! `transcode::transcode_track`). No mezcla la biblioteca de YouTube con la
//! biblioteca local escaneada por el Importer — son tablas separadas (ver
//! `db::models::YoutubeTrack`).

pub mod cache;
pub mod download;
pub mod preview;
pub mod probe;

pub use download::{download_track, DownloadedMedia};
pub use preview::resolve_audio_stream_url;
pub use probe::{probe_url, YoutubeProbeResult, YoutubeVideoInfo};

use std::time::Duration;

use tokio::process::Command;

use crate::error::YoutubeError;

/// Tope de tiempo para un análisis (`-J --flat-playlist`). Con el tope de
/// entradas de abajo esto no debería acercarse siquiera, pero sin un límite
/// duro cualquier estancamiento de red deja el spinner de "Analizando..."
/// girando para siempre en vez de mostrar un error.
pub(crate) const PROBE_TIMEOUT: Duration = Duration::from_secs(60);
/// Una descarga real (sobre todo en video, mezclando pistas) puede tardar
/// varios minutos en una conexión lenta — el tope es generoso a propósito.
pub(crate) const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(20 * 60);

/// Corre `cmd` con un tope de tiempo duro. Sin esto, un yt-dlp colgado (red
/// caída a mitad de una respuesta, extractor con un bug) deja el `await`
/// del comando Tauri esperando para siempre, y con él el spinner del
/// frontend — nunca llega ni un error.
pub(crate) async fn run_with_timeout(
    mut cmd: Command,
    duration: Duration,
) -> Result<std::process::Output, YoutubeError> {
    // Si el timeout de arriba se cumple, o si quien llama cancela por su
    // cuenta (ver `commands::youtube_commands::probe_youtube_url`, que
    // corre esto contra un `tokio::select!`), el future de `cmd.output()`
    // se dropea a mitad de camino. Sin `kill_on_drop`, el proceso de
    // yt-dlp (y el `ffmpeg`/merge que a veces lanza por su cuenta) queda
    // huérfano corriendo en segundo plano en vez de morir con él.
    cmd.kill_on_drop(true);
    let output = tokio::time::timeout(duration, cmd.output())
        .await
        .map_err(|_| YoutubeError::Timeout)?
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                YoutubeError::YtdlpNotFound
            } else {
                YoutubeError::Io(e)
            }
        })?;
    Ok(output)
}

/// yt-dlp no distingue "video no disponible" de cualquier otro fallo con un
/// código de salida propio — se reconoce por texto en stderr. Es una
/// heurística (no cubre cada variante de mensaje de todas las versiones/
/// locales de yt-dlp), pero cubre los casos reales más comunes: video
/// privado, eliminado o con la cuenta del creador dada de baja.
const UNAVAILABLE_MARKERS: &[&str] = &[
    "video unavailable",
    "this video is private",
    "video has been removed",
    "account associated with this video has been terminated",
    "this video is no longer available",
    "content isn't available",
    "video is unavailable",
];

pub(crate) fn classify_ytdlp_stderr(stderr: String) -> YoutubeError {
    let lowered = stderr.to_lowercase();
    if UNAVAILABLE_MARKERS.iter().any(|marker| lowered.contains(marker)) {
        YoutubeError::VideoUnavailable
    } else {
        YoutubeError::YtdlpFailed(stderr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Solo Unix: usa `sleep`/`true` del sistema como sustituto genérico de
    /// un proceso real; en Windows no existen como binarios en el PATH.
    #[cfg(unix)]
    #[tokio::test]
    async fn run_with_timeout_gives_up_on_a_command_that_never_finishes() {
        let mut cmd = Command::new("sleep");
        cmd.arg("5");
        let result = run_with_timeout(cmd, Duration::from_millis(50)).await;
        assert!(matches!(result, Err(YoutubeError::Timeout)));
    }

    /// Ejercita el mismo patrón que `probe_youtube_url`: una cancelación
    /// externa (`Notify`) le gana la carrera a un proceso todavía corriendo
    /// dentro de un `tokio::select!`. Sin `kill_on_drop` esto pasaría igual
    /// (el `select!` no espera a la rama perdedora), pero confirma que
    /// perder la carrera no cuelga nada y devuelve rápido.
    /// Solo Unix: mismo motivo que el test anterior (`sleep`).
    #[cfg(unix)]
    #[tokio::test]
    async fn a_notified_cancellation_wins_the_race_against_a_slow_process() {
        let notify = std::sync::Arc::new(tokio::sync::Notify::new());
        let notify_for_cancel = std::sync::Arc::clone(&notify);
        tokio::spawn(async move {
            notify_for_cancel.notify_one();
        });

        let mut cmd = Command::new("sleep");
        cmd.arg("30");

        let start = std::time::Instant::now();
        let result = tokio::select! {
            result = run_with_timeout(cmd, Duration::from_secs(60)) => result,
            _ = notify.notified() => Err(YoutubeError::Cancelled),
        };

        assert!(matches!(result, Err(YoutubeError::Cancelled)));
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    /// Solo Unix: mismo motivo que los anteriores (`true`).
    #[cfg(unix)]
    #[tokio::test]
    async fn run_with_timeout_returns_the_output_of_a_fast_command() {
        let cmd = Command::new("true");
        let result = run_with_timeout(cmd, Duration::from_secs(5)).await;
        assert!(result.unwrap().status.success());
    }

    /// Equivalente Windows de los tres tests de arriba: usa `cmd.exe /c`
    /// con `ping`/`exit` en vez de `sleep`/`true`, que no existen ahí.
    #[cfg(windows)]
    #[tokio::test]
    async fn run_with_timeout_gives_up_on_a_command_that_never_finishes() {
        let mut cmd = Command::new("cmd");
        cmd.args(["/c", "ping -n 6 127.0.0.1 >NUL"]);
        let result = run_with_timeout(cmd, Duration::from_millis(200)).await;
        assert!(matches!(result, Err(YoutubeError::Timeout)));
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn a_notified_cancellation_wins_the_race_against_a_slow_process() {
        let notify = std::sync::Arc::new(tokio::sync::Notify::new());
        let notify_for_cancel = std::sync::Arc::clone(&notify);
        tokio::spawn(async move {
            notify_for_cancel.notify_one();
        });

        let mut cmd = Command::new("cmd");
        cmd.args(["/c", "ping -n 31 127.0.0.1 >NUL"]);

        let start = std::time::Instant::now();
        let result = tokio::select! {
            result = run_with_timeout(cmd, Duration::from_secs(60)) => result,
            _ = notify.notified() => Err(YoutubeError::Cancelled),
        };

        assert!(matches!(result, Err(YoutubeError::Cancelled)));
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn run_with_timeout_returns_the_output_of_a_fast_command() {
        let mut cmd = Command::new("cmd");
        cmd.args(["/c", "exit 0"]);
        let result = run_with_timeout(cmd, Duration::from_secs(5)).await;
        assert!(result.unwrap().status.success());
    }
}
