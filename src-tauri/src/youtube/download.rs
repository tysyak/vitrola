use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;

use crate::db::models::DownloadMode;
use crate::error::YoutubeError;

use super::probe::YoutubeProbeResult;
use super::{cache, classify_ytdlp_stderr, run_with_timeout, DOWNLOAD_TIMEOUT};

/// Tope generoso para bajar una sola miniatura — no es una descarga
/// pesada, así que si se cuelga es casi seguro un problema de red, no algo
/// por lo que valga la pena esperar minutos.
const THUMBNAIL_TIMEOUT: Duration = Duration::from_secs(15);

/// Un `HTTP Error 403: Forbidden` puntual de las URLs firmadas de YouTube es
/// común y casi siempre transitorio — reproducido a mano: el mismo comando
/// que falló volvió a andar al tiro en el segundo intento, sin cambiar nada.
/// yt-dlp reintenta internamente muchas cosas, pero no todas — este es un
/// reintento propio, extra, específico para la descarga completa.
const MAX_DOWNLOAD_ATTEMPTS: u32 = 3;
const RETRY_DELAY: Duration = Duration::from_secs(2);

/// Resultado de una descarga ya completa: la pista (audio o video, según el
/// modo pedido), su miniatura ya cacheada localmente si se pudo bajar
/// (necesaria para poder usarla como `cover_art_path` vía `convertFileSrc`
/// — una URL remota no sirve ahí) y los tags del creador (para precargar el
/// editor de tags del video, ver `db::queries::set_video_tags`).
pub struct DownloadedMedia {
    pub file_path: PathBuf,
    pub thumbnail_path: Option<PathBuf>,
    pub tags: Vec<String>,
}

/// Traduce la calidad elegida por el usuario (una etiqueta simple, no una
/// lista cruda de `--list-formats`) al selector de formato `-f` de yt-dlp.
/// `"best"` es el valor por defecto (máxima calidad disponible); cualquier
/// otro valor es un tope explícito (altura en px para video, kbps para
/// audio).
fn format_selector(mode: DownloadMode, quality: &str) -> String {
    match mode {
        DownloadMode::Audio => "bestaudio/best".to_string(),
        DownloadMode::Video => {
            if quality == "best" {
                "bestvideo+bestaudio/best".to_string()
            } else {
                format!("bestvideo[height<={quality}]+bestaudio/best[height<={quality}]")
            }
        }
    }
}

/// `symphonia` (nuestro decodificador, module 5) no trae códec Opus — no es
/// un problema de configuración, el crate simplemente no lo implementa (ver
/// `symphonia-codec-*` publicados: aac/alac/flac/mp1/mp2/mp3/pcm/vorbis, sin
/// opus). El mejor audio nativo de YouTube casi siempre es Opus en un
/// contenedor Ogg/WebM, así que un `-x` sin forzar formato deja un archivo
/// que se descarga bien pero no se puede reproducir. Por eso `-x` siempre
/// fuerza mp3 (ampliamente soportado), incluso en "mejor disponible" — ahí
/// se pide la mejor calidad VBR de mp3 (`-q:a 0`) en vez de mantener el
/// códec original.
fn audio_quality_arg(quality: &str) -> String {
    if quality == "best" {
        "0".to_string()
    } else {
        format!("{quality}K")
    }
}

async fn download_thumbnail(
    download_dir: Option<&str>,
    video_id: &str,
    url: &str,
) -> Result<PathBuf, YoutubeError> {
    let dest = cache::thumbnail_path(download_dir, video_id)?;
    let bytes = tokio::time::timeout(THUMBNAIL_TIMEOUT, async {
        reqwest::get(url).await?.bytes().await
    })
    .await
    .map_err(|_| YoutubeError::Timeout)??;
    std::fs::write(&dest, &bytes)?;
    Ok(dest)
}

fn build_download_command(
    ytdlp_binary: &Path,
    url: &str,
    output_template: &Path,
    mode: DownloadMode,
    quality: &str,
) -> Command {
    let mut cmd = Command::new(ytdlp_binary);
    cmd.stdin(Stdio::null());
    cmd.arg("--no-warnings")
        .arg("-f")
        .arg(format_selector(mode, quality))
        .arg("-o")
        .arg(output_template)
        .arg("--print")
        .arg("after_move:filepath");

    if mode == DownloadMode::Audio {
        cmd.arg("-x")
            .arg("--audio-format")
            .arg("mp3")
            .arg("--audio-quality")
            .arg(audio_quality_arg(quality));
    } else {
        cmd.arg("--merge-output-format").arg("mp4");
    }

    cmd.arg(url);
    cmd
}

/// Descarga `video_id` en el `mode`/`quality` pedidos (module YouTube).
/// Igual que `transcode::transcode_track`, se cachea en disco por
/// (video_id, mode, quality): si ya existe un archivo con ese nombre base
/// no se vuelve a invocar yt-dlp.
#[allow(clippy::too_many_arguments)]
pub async fn download_track(
    ytdlp_binary: &Path,
    url: &str,
    video_id: &str,
    mode: DownloadMode,
    quality: &str,
    thumbnail_url: Option<&str>,
    download_dir: Option<&str>,
) -> Result<DownloadedMedia, YoutubeError> {
    let mode_label = match mode {
        DownloadMode::Audio => "audio",
        DownloadMode::Video => "video",
    };
    let output_template = cache::download_output_template(download_dir, video_id, mode_label, quality)?;

    let mut last_failure = None;
    let output = 'attempts: {
        for attempt in 1..=MAX_DOWNLOAD_ATTEMPTS {
            let cmd = build_download_command(ytdlp_binary, url, &output_template, mode, quality);
            let output = run_with_timeout(cmd, DOWNLOAD_TIMEOUT).await?;

            if output.status.success() {
                break 'attempts output;
            }

            let err = classify_ytdlp_stderr(String::from_utf8_lossy(&output.stderr).into_owned());
            // Solo se reintenta un fallo genérico de yt-dlp (típicamente un
            // 403 transitorio de las URLs firmadas de YouTube) — un video
            // confirmado no disponible no se arregla reintentando.
            if attempt == MAX_DOWNLOAD_ATTEMPTS || !matches!(err, YoutubeError::YtdlpFailed(_)) {
                return Err(err);
            }
            log::warn!(
                "descarga de {video_id} falló (intento {attempt}/{MAX_DOWNLOAD_ATTEMPTS}), reintentando: {err}"
            );
            last_failure = Some(err);
            tokio::time::sleep(RETRY_DELAY).await;
        }
        // Inalcanzable: el bucle siempre `return`s o `break`s antes de
        // agotarse, pero el compilador no puede verlo sin esto.
        return Err(last_failure.unwrap_or(YoutubeError::Parse("reintentos agotados".into())));
    };

    let stdout = String::from_utf8_lossy(&output.stdout);
    let file_path = stdout
        .lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| {
            YoutubeError::Parse("yt-dlp no reportó la ruta final del archivo descargado".into())
        })?;

    let thumbnail_path = match thumbnail_url {
        Some(url) => download_thumbnail(download_dir, video_id, url).await.ok(),
        None => None,
    };

    // Los tags del creador no vienen en la respuesta "flat" que usa una
    // entrada de lista (ver `probe::YoutubeVideoInfo::tags`); un video
    // suelto ya descargado sí resuelve la extracción completa, así que se
    // vuelve a consultar acá. No es fatal si falla: los tags son un
    // agregado editable después, no algo de lo que dependa la descarga.
    let tags = match super::probe::probe_url(ytdlp_binary, url).await {
        Ok(YoutubeProbeResult::Video(info)) => info.tags,
        _ => Vec::new(),
    };

    Ok(DownloadedMedia {
        file_path,
        thumbnail_path,
        tags,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn best_video_quality_has_no_height_cap() {
        assert_eq!(format_selector(DownloadMode::Video, "best"), "bestvideo+bestaudio/best");
    }

    #[test]
    fn capped_video_quality_adds_a_height_filter() {
        let selector = format_selector(DownloadMode::Video, "720");
        assert!(selector.contains("height<=720"));
    }

    #[test]
    fn audio_mode_always_uses_the_same_source_selector() {
        assert_eq!(format_selector(DownloadMode::Audio, "best"), "bestaudio/best");
        assert_eq!(format_selector(DownloadMode::Audio, "128"), "bestaudio/best");
    }

    #[test]
    fn best_audio_quality_asks_for_the_best_mp3_vbr_instead_of_keeping_opus() {
        // symphonia no decodifica Opus (ver comentario en audio_quality_arg);
        // "mejor disponible" tiene que forzar un re-encode igual, a la
        // mejor calidad de mp3, no dejar el códec nativo de YouTube.
        assert_eq!(audio_quality_arg("best"), "0");
    }

    #[test]
    fn capped_audio_quality_maps_to_a_kbps_target() {
        assert_eq!(audio_quality_arg("128"), "128K");
    }

    #[test]
    fn audio_download_command_never_asks_ytdlp_to_keep_the_native_codec() {
        let cmd = build_download_command(
            Path::new("yt-dlp"),
            "https://example.com",
            Path::new("/tmp/out.%(ext)s"),
            DownloadMode::Audio,
            "best",
        );
        let args: Vec<_> = cmd
            .as_std()
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let format_flag_index = args.iter().position(|a| a == "--audio-format").unwrap();
        assert_eq!(args[format_flag_index + 1], "mp3");
    }

    #[tokio::test]
    async fn missing_ytdlp_binary_is_a_typed_error_not_a_panic() {
        let result = download_track(
            Path::new("/no/existe/yt-dlp-binario"),
            "https://example.com/watch?v=abc",
            "abc",
            DownloadMode::Audio,
            "best",
            None,
            None,
        )
        .await;
        assert!(matches!(result, Err(YoutubeError::YtdlpNotFound)));
    }

    /// Reproduce el 403 transitorio real (ver conversación): un binario
    /// `yt-dlp` de mentira que falla la primera vez y anda a la segunda —
    /// exactamente lo que se observó a mano contra la API real de YouTube.
    /// Solo Unix: se basa en un script `/bin/sh` con permisos ejecutables,
    /// que no existe como concepto en Windows.
    #[cfg(unix)]
    #[tokio::test]
    async fn download_track_retries_a_transient_ytdlp_failure() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let counter_path = dir.path().join("attempts");
        let script_path = dir.path().join("fake-yt-dlp.sh");
        std::fs::write(
            &script_path,
            format!(
                r#"#!/bin/sh
COUNT=$(cat "{count_file}" 2>/dev/null || echo 0)
COUNT=$((COUNT + 1))
echo "$COUNT" > "{count_file}"
if [ "$COUNT" -eq 1 ]; then
  echo "ERROR: unable to download video data: HTTP Error 403: Forbidden" >&2
  exit 1
fi
echo "/tmp/fake/final.opus"
"#,
                count_file = counter_path.display()
            ),
        )
        .unwrap();
        let mut perms = std::fs::metadata(&script_path).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&script_path, perms).unwrap();

        let result = download_track(
            &script_path,
            "https://example.com/watch?v=abc",
            "abc",
            DownloadMode::Audio,
            "best",
            None,
            None,
        )
        .await;

        let media = result.expect("debería recuperarse tras reintentar el 403 transitorio");
        assert_eq!(media.file_path, PathBuf::from("/tmp/fake/final.opus"));

        let attempts: u32 = std::fs::read_to_string(&counter_path)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        assert!(attempts >= 2, "se esperaba al menos un reintento, hubo {attempts} invocaciones");
    }

    /// Solo Unix: mismo motivo que el test anterior (script `/bin/sh`).
    #[cfg(unix)]
    #[tokio::test]
    async fn download_track_gives_up_after_max_attempts_of_persistent_failures() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let script_path = dir.path().join("always-fails.sh");
        std::fs::write(
            &script_path,
            "#!/bin/sh\necho 'ERROR: unable to download video data: HTTP Error 403: Forbidden' >&2\nexit 1\n",
        )
        .unwrap();
        let mut perms = std::fs::metadata(&script_path).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&script_path, perms).unwrap();

        let result = download_track(
            &script_path,
            "https://example.com/watch?v=abc",
            "abc",
            DownloadMode::Audio,
            "best",
            None,
            None,
        )
        .await;

        assert!(matches!(result, Err(YoutubeError::YtdlpFailed(_))));
    }

    // Requiere red y el yt-dlp real del sistema; se excluye del `cargo test`
    // normal y se corre a propósito con `cargo test -- --ignored`, mismo
    // criterio que `transcode::ffmpeg`/`tagging::musicbrainz`. Existe porque
    // "se descargó bien" y "se puede reproducir" son cosas distintas — ver
    // el comentario de `audio_quality_arg` sobre por qué symphonia no puede
    // con el Opus nativo de YouTube.
    #[tokio::test]
    #[ignore]
    async fn downloaded_audio_is_actually_decodable_by_symphonia() {
        let media = download_track(
            Path::new("yt-dlp"),
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "dQw4w9WgXcQ",
            DownloadMode::Audio,
            "best",
            None,
            None,
        )
        .await
        .expect("la descarga debería funcionar");

        assert_eq!(media.file_path.extension().unwrap(), "mp3");
        crate::audio::decoder::open_track(&media.file_path)
            .expect("symphonia debería poder abrir/decodificar el mp3 resultante");

        std::fs::remove_file(&media.file_path).ok();
    }
}
