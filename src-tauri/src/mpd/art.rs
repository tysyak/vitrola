//! Carátulas de canciones de MPD: `readpicture` (embebida en el archivo)
//! con `albumart` (cover.jpg/png de la carpeta) como respaldo. Usa una
//! conexión corta y aparte de la conexión persistente de `idle` — meter
//! el framing binario en esa máquina de estados la complicaría sin
//! necesidad, y MPD soporta perfectamente abrir una conexión nueva por
//! cada pedido de este tipo (varios clientes reales hacen lo mismo).
//!
//! Formato de respuesta verificado a mano contra un servidor real: si hay
//! carátula, 3 líneas de cabecera (`size`/`type`/`binary`) seguidas de
//! exactamente `binary: N` bytes crudos, un `\n` suelto, y el `OK` normal.
//! Si no hay carátula, la respuesta es directamente `OK` (sin cabecera).

use std::io::{BufReader, Read};
use std::net::TcpStream;
use std::path::PathBuf;

use super::cache;
use super::client::{connect_and_handshake, read_line, send_command, MpdConnectionConfig, COMMAND_READ_TIMEOUT};
use super::protocol;
use crate::error::MpdError;

/// Límite defensivo de tamaño total: nunca debería acercarse a esto con
/// una carátula real, es solo para no acumular sin límite si un servidor
/// devuelve algo inesperado.
const MAX_ART_BYTES: usize = 16 * 1024 * 1024;

fn parse_header_number(line: &str, field: &str) -> Result<usize, MpdError> {
    line.strip_prefix(&format!("{field}: "))
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| MpdError::Protocol(format!("cabecera inesperada de carátula: {line}")))
}

fn parse_header_string(line: &str, field: &str) -> String {
    line.strip_prefix(&format!("{field}: ")).unwrap_or(line).to_string()
}

/// Pagina `command "<uri>" <offset>` hasta juntar toda la imagen. `None`
/// tanto para un `OK` vacío (sin carátula) como para cualquier `ACK` de
/// estos dos comandos — no vale la pena distinguir causas, el resultado
/// para quien llama es el mismo: no hay nada que mostrar.
fn fetch_binary(
    reader: &mut BufReader<TcpStream>,
    command: &str,
    uri: &str,
) -> Result<Option<(String, Vec<u8>)>, MpdError> {
    let mut mime: Option<String> = None;
    let mut bytes = Vec::new();
    let mut offset = 0usize;

    loop {
        let line = format!("{command} {} {offset}", protocol::quote_arg(uri));
        send_command(reader, &line)?;

        let first = read_line(reader, COMMAND_READ_TIMEOUT)?;
        if first == "OK" {
            break;
        }
        if first.starts_with("ACK ") {
            return Ok(None);
        }

        let total_size = parse_header_number(&first, "size")?;
        let type_line = read_line(reader, COMMAND_READ_TIMEOUT)?;
        if mime.is_none() {
            mime = Some(parse_header_string(&type_line, "type"));
        }
        let binary_line = read_line(reader, COMMAND_READ_TIMEOUT)?;
        let chunk_len = parse_header_number(&binary_line, "binary")?;

        if bytes.len() + chunk_len > MAX_ART_BYTES {
            return Err(MpdError::Protocol("carátula demasiado grande".to_string()));
        }

        let mut chunk = vec![0u8; chunk_len];
        reader.get_ref().set_read_timeout(Some(COMMAND_READ_TIMEOUT))?;
        reader.read_exact(&mut chunk)?;
        bytes.extend_from_slice(&chunk);

        // El `\n` suelto que sigue a los bytes crudos, y después el `OK`.
        read_line(reader, COMMAND_READ_TIMEOUT)?;
        let terminator = read_line(reader, COMMAND_READ_TIMEOUT)?;
        protocol::parse_response_terminator(&terminator)?;

        if chunk_len == 0 || bytes.len() >= total_size {
            break;
        }
        offset += chunk_len;
    }

    if bytes.is_empty() {
        Ok(None)
    } else {
        Ok(Some((mime.unwrap_or_else(|| "application/octet-stream".to_string()), bytes)))
    }
}

/// Intenta `readpicture` (carátula embebida en el archivo) y si no hay
/// nada, cae a `albumart` (cover.jpg/png de la carpeta).
pub(crate) fn fetch_art_blocking(config: &MpdConnectionConfig, uri: &str) -> Result<Option<(String, Vec<u8>)>, MpdError> {
    let mut reader = connect_and_handshake(config)?;
    if let Some(result) = fetch_binary(&mut reader, "readpicture", uri)? {
        return Ok(Some(result));
    }
    fetch_binary(&mut reader, "albumart", uri)
}

/// Busca en caché primero; si no está, la pide y la guarda. `None` si la
/// canción no tiene carátula (ni embebida ni de carpeta) — no es un error,
/// tratamiento no-fatal igual que las miniaturas de YouTube.
pub fn fetch_and_cache(config: &MpdConnectionConfig, uri: &str) -> Result<Option<PathBuf>, MpdError> {
    if let Some(cached) = cache::find_cached(&config.host, config.port, uri)? {
        return Ok(Some(cached));
    }
    match fetch_art_blocking(config, uri)? {
        Some((mime, bytes)) => Ok(Some(cache::write_art(&config.host, config.port, uri, &mime, &bytes)?)),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::spawn_test_mpd;

    /// Genera, con el `ffmpeg` del sistema, un FLAC de 1s con una imagen de
    /// 8x8 embebida como carátula (`-disposition:v attached_pic`) — mismo
    /// truco usado a mano durante la investigación de este protocolo.
    fn write_track_with_embedded_art(path: &std::path::Path) -> bool {
        std::process::Command::new("ffmpeg")
            .args([
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=1",
                "-f",
                "lavfi",
                "-i",
                "color=c=blue:s=8x8:d=1",
                "-map",
                "0:a",
                "-map",
                "1:v",
                "-c:a",
                "flac",
                "-c:v",
                "png",
                "-disposition:v",
                "attached_pic",
                "-y",
                "-loglevel",
                "error",
            ])
            .arg(path)
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    }

    fn write_track_without_art(path: &std::path::Path) -> bool {
        std::process::Command::new("ffmpeg")
            .args(["-f", "lavfi", "-i", "sine=frequency=220:duration=1", "-c:a", "flac", "-y", "-loglevel", "error"])
            .arg(path)
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    }

    fn wait_for_indexed(reader: &mut BufReader<TcpStream>) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            crate::mpd::client::send_and_read(reader, "update").unwrap();
            let body = crate::mpd::client::send_and_read(reader, "listall").unwrap();
            if !protocol::parse_song_list(&body).is_empty() {
                return;
            }
            if std::time::Instant::now() >= deadline {
                panic!("mpd no terminó de indexar a tiempo");
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    #[test]
    #[ignore]
    fn fetches_the_embedded_cover_art_of_a_real_track() {
        let (mut child, port, dir) = spawn_test_mpd();
        let track_path = dir.path().join("music").join("with-art.flac");
        assert!(write_track_with_embedded_art(&track_path), "necesita `ffmpeg` en el PATH");

        let config = MpdConnectionConfig {
            host: "127.0.0.1".to_string(),
            port,
            password: None,
        };
        let mut reader = connect_and_handshake(&config).unwrap();
        wait_for_indexed(&mut reader);

        let (mime, bytes) = fetch_art_blocking(&config, "with-art.flac").unwrap().expect("se esperaba una carátula embebida");
        assert_eq!(mime, "image/png");
        assert!(!bytes.is_empty());
        assert!(bytes.starts_with(b"\x89PNG"));

        let _ = child.kill();
    }

    #[test]
    #[ignore]
    fn returns_none_for_a_track_without_any_art() {
        let (mut child, port, dir) = spawn_test_mpd();
        let track_path = dir.path().join("music").join("without-art.flac");
        assert!(write_track_without_art(&track_path), "necesita `ffmpeg` en el PATH");

        let config = MpdConnectionConfig {
            host: "127.0.0.1".to_string(),
            port,
            password: None,
        };
        let mut reader = connect_and_handshake(&config).unwrap();
        wait_for_indexed(&mut reader);

        assert!(fetch_art_blocking(&config, "without-art.flac").unwrap().is_none());

        let _ = child.kill();
    }

    #[test]
    #[ignore]
    fn fetch_and_cache_writes_the_file_and_reuses_it_on_the_second_call() {
        let (mut child, port, dir) = spawn_test_mpd();
        let track_path = dir.path().join("music").join("with-art.flac");
        assert!(write_track_with_embedded_art(&track_path), "necesita `ffmpeg` en el PATH");

        let config = MpdConnectionConfig {
            host: "127.0.0.1".to_string(),
            port,
            password: None,
        };
        let mut reader = connect_and_handshake(&config).unwrap();
        wait_for_indexed(&mut reader);

        let first_path = fetch_and_cache(&config, "with-art.flac").unwrap().expect("se esperaba una carátula");
        assert!(first_path.exists());

        let _ = child.kill();

        // Sin servidor corriendo: si `fetch_and_cache` intentara pedirla de
        // nuevo por red, esto fallaría — confirma que usó la caché.
        let second_path = fetch_and_cache(&config, "with-art.flac").unwrap();
        assert_eq!(second_path, Some(first_path));
    }
}
