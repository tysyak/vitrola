//! Utilidades compartidas *solo para tests* (`#[cfg(test)]` en lib.rs): no
//! hay fixtures binarios en el repo, se sintetiza un WAV PCM mínimo pero
//! válido al vuelo, así `lofty` (tags) y `symphonia` (decodificación)
//! tienen un archivo real que leer sin depender de assets externos.

use std::net::TcpStream;
use std::path::Path;
use std::time::{Duration, Instant};

pub fn write_test_wav(path: &Path, sample_rate: u32, num_samples: u32) {
    let num_channels: u16 = 1;
    let bits_per_sample: u16 = 16;
    let byte_rate = sample_rate * u32::from(num_channels) * u32::from(bits_per_sample) / 8;
    let block_align = num_channels * bits_per_sample / 8;
    let data_size = num_samples * u32::from(block_align);

    let mut buf = Vec::with_capacity(44 + data_size as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_size).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&num_channels.to_le_bytes());
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    buf.extend_from_slice(&block_align.to_le_bytes());
    buf.extend_from_slice(&bits_per_sample.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_size.to_le_bytes());

    // Onda senoidal de 440Hz a volumen bajo: contenido de audio real, no silencio.
    for i in 0..num_samples {
        let t = i as f32 / sample_rate as f32;
        let sample = (t * 440.0 * std::f32::consts::TAU).sin() * f32::from(i16::MAX) * 0.2;
        buf.extend_from_slice(&(sample as i16).to_le_bytes());
    }

    std::fs::write(path, buf).expect("escribir el WAV de prueba no debería fallar");
}

/// Levanta una instancia real de `mpd` (binario del sistema) con un
/// `music_directory`/estado propios en un directorio temporal y una
/// salida de audio `null`, escuchando en un puerto libre elegido al azar.
/// Requiere el binario `mpd` en el `PATH` — por eso todo lo que la usa
/// está `#[ignore]`, igual que los tests de `transcode::ffmpeg` que
/// requieren el `ffmpeg` real del sistema. Compartida entre
/// `mpd::client::tests` y `mpd::art::tests`.
pub fn spawn_test_mpd() -> (std::process::Child, u16, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("music")).unwrap();
    std::fs::create_dir_all(dir.path().join("playlists")).unwrap();

    // Reservar el puerto con un bind propio y soltarlo enseguida: hay una
    // ventana de carrera teórica, pero es el mismo truco estándar para
    // "dame un puerto libre" en tests, y de sobra suficiente acá.
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();

    let config_path = dir.path().join("mpd.conf");
    std::fs::write(
        &config_path,
        format!(
            "music_directory \"{}\"\n\
             playlist_directory \"{}\"\n\
             db_file \"{}\"\n\
             log_file \"{}\"\n\
             pid_file \"{}\"\n\
             state_file \"{}\"\n\
             port \"{port}\"\n\
             bind_to_address \"127.0.0.1\"\n\
             audio_output {{\n    type \"null\"\n    name \"null\"\n}}\n",
            dir.path().join("music").display(),
            dir.path().join("playlists").display(),
            dir.path().join("mpd.db").display(),
            dir.path().join("mpd.log").display(),
            dir.path().join("mpd.pid").display(),
            dir.path().join("mpd.state").display(),
        ),
    )
    .unwrap();

    let child = std::process::Command::new("mpd")
        .arg("--no-daemon")
        .arg(&config_path)
        .spawn()
        .expect("se necesita el binario `mpd` en el PATH para este test");

    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            break;
        }
        if Instant::now() >= deadline {
            panic!("mpd no levantó a tiempo");
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    (child, port, dir)
}
