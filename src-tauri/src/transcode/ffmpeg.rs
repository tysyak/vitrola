use std::path::{Path, PathBuf};
use std::process::Stdio;

use tokio::process::Command;

use crate::error::TranscodeError;
use crate::tagging;

use super::cache::cache_path;

/// Transcodifica `source` a `target_format` (con `target_bitrate` opcional
/// en kbps) invocando `ffmpeg` de forma asíncrona. Usa la caché de
/// `~/.cache/vitrola/transcode` para no repetir una conversión ya hecha, y
/// reinyecta tags + portada del original en el resultado (Integridad de
/// Tags, module 3) antes de devolver la ruta final.
pub async fn transcode_track(
    ffmpeg_binary: &Path,
    source: &Path,
    source_hash: &str,
    target_format: &str,
    target_bitrate: Option<u32>,
) -> Result<PathBuf, TranscodeError> {
    let dest = cache_path(source_hash, target_format, target_bitrate)?;
    if dest.exists() {
        return Ok(dest);
    }

    let mut cmd = Command::new(ffmpeg_binary);
    // `-nostdin` + stdin nula: ffmpeg no debe intentar leer del stdin del
    // proceso padre (Tauri no tiene una consola interactiva detrás), o se
    // queda colgado esperando confirmación indefinidamente.
    cmd.stdin(Stdio::null());
    cmd.arg("-nostdin").arg("-y").arg("-i").arg(source);
    if let Some(bitrate) = target_bitrate {
        cmd.arg("-b:a").arg(format!("{bitrate}k"));
    }
    cmd.arg(&dest);

    let output = cmd.output().await.map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            TranscodeError::FfmpegNotFound
        } else {
            TranscodeError::Io(e)
        }
    })?;

    if !output.status.success() {
        // El propio archivo de caché parcial (si ffmpeg llegó a crearlo)
        // no debe quedar ahí simulando un cache hit válido la próxima vez.
        let _ = std::fs::remove_file(&dest);
        return Err(TranscodeError::FfmpegFailed(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }

    if let Err(err) = tagging::copy_tags(source, &dest) {
        // No abortamos la transcodificación por esto: el audio ya es
        // válido, solo le faltarían los tags. Se deja constancia en logs.
        log::warn!("no se pudieron copiar los tags a {}: {err}", dest.display());
    }

    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::write_test_wav;

    #[tokio::test]
    async fn missing_ffmpeg_binary_is_a_typed_error_not_a_panic() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("in.wav");
        write_test_wav(&source, 44_100, 4_410);

        let result = transcode_track(
            Path::new("/no/existe/ffmpeg-binario"),
            &source,
            "hash123",
            "mp3",
            Some(192),
        )
        .await;
        assert!(matches!(result, Err(TranscodeError::FfmpegNotFound)));
    }

    // Requiere el binario real de ffmpeg instalado; se excluye del `cargo
    // test` normal y se corre a propósito con `cargo test -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn transcodes_a_real_wav_with_the_system_ffmpeg() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("in.wav");
        write_test_wav(&source, 44_100, 44_100);
        crate::tagging::write_tags(
            &source,
            &crate::tagging::TagSnapshot {
                title: Some("Prueba".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

        let dest = transcode_track(
            Path::new("ffmpeg"),
            &source,
            "hash-integracion",
            "mp3",
            Some(192),
        )
        .await
        .unwrap();

        assert!(dest.exists());
        let tags = crate::tagging::read_tags(&dest).unwrap();
        assert_eq!(tags.title, Some("Prueba".to_string()));

        std::fs::remove_file(&dest).ok();
    }
}
