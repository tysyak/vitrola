use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cpal::traits::{DeviceTrait, StreamTrait};
use serde::{Deserialize, Serialize};

use super::decoder::decode_file;
use super::output::{default_output_device, matching_output_config};
use super::spectrum::SpectrumAnalyzer;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaybackState {
    Stopped,
    /// Decodificando el archivo completo a memoria (module 5) antes de
    /// poder arrancar el stream de salida. Para una pista larga esto
    /// puede tardar unos segundos nada despreciables — sin este estado
    /// intermedio, la UI no tiene forma de distinguir "está cargando" de
    /// "no hizo nada", lo que invita a reclickear play y cancelar/reiniciar
    /// la decodificación en curso una y otra vez sin que llegue a sonar.
    Loading,
    Playing,
    Paused,
}

enum PlaybackCommand {
    Play(PathBuf),
    Pause,
    Resume,
    Stop,
}

/// Orquestador de reproducción (module 5): decodificación + salida cpal
/// corren enteramente en un hilo dedicado, nunca en el hilo de IPC de
/// Tauri (normativa "Bloqueos UI"). El control llega por un `mpsc` desde
/// cualquier hilo que llame a `play`/`pause`/`resume`/`stop`.
pub struct AudioPlayer {
    tx: mpsc::Sender<PlaybackCommand>,
    state: Arc<Mutex<PlaybackState>>,
    spectrum: Arc<Mutex<Vec<f32>>>,
}

impl AudioPlayer {
    pub fn spawn() -> Self {
        let (tx, rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(PlaybackState::Stopped));
        let spectrum = Arc::new(Mutex::new(Vec::new()));
        let state_for_thread = Arc::clone(&state);
        let spectrum_for_thread = Arc::clone(&spectrum);

        std::thread::spawn(move || run(rx, state_for_thread, spectrum_for_thread));

        Self { tx, state, spectrum }
    }

    /// Encola la reproducción de `path`. Es "fire and forget": si falla la
    /// decodificación o no hay dispositivo de salida, el hilo de audio deja
    /// el estado en `Stopped` — el llamador debe consultar [`Self::state`]
    /// (o, ya wireado a comandos Tauri, escuchar el evento correspondiente)
    /// en vez de esperar un `Result` síncrono de esta llamada.
    pub fn play(&self, path: PathBuf) {
        let _ = self.tx.send(PlaybackCommand::Play(path));
    }

    pub fn pause(&self) {
        let _ = self.tx.send(PlaybackCommand::Pause);
    }

    pub fn resume(&self) {
        let _ = self.tx.send(PlaybackCommand::Resume);
    }

    pub fn stop(&self) {
        let _ = self.tx.send(PlaybackCommand::Stop);
    }

    pub fn state(&self) -> PlaybackState {
        *self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Últimas `BAR_COUNT` magnitudes calculadas por el analizador de
    /// espectro, o un vector vacío si no hay ninguna pista sonando todavía.
    /// Pensado para que el frontend lo sondee a ~30-60 fps mientras dibuja
    /// el visualizador; no hay push por eventos porque redibujar un canvas
    /// encaja mejor con `requestAnimationFrame` que con IPC.
    pub fn spectrum(&self) -> Vec<f32> {
        self.spectrum
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }
}

fn set_state(state: &Mutex<PlaybackState>, value: PlaybackState) {
    *state.lock().unwrap_or_else(|p| p.into_inner()) = value;
}

fn start_stream(
    path: &Path,
    paused: Arc<AtomicBool>,
    finished: Arc<AtomicBool>,
    spectrum: Arc<Mutex<Vec<f32>>>,
) -> Result<cpal::Stream, crate::error::AudioError> {
    let decoded = decode_file(path)?;
    let device = default_output_device()?;
    let config = matching_output_config(&device, decoded.spec)?;
    let channels = config.channels as usize;

    let samples = decoded.samples;
    let mut pos = 0usize;
    let mut analyzer = SpectrumAnalyzer::new(spectrum);

    let stream = device
        .build_output_stream(
            &config,
            move |data: &mut [f32], _| {
                if paused.load(Ordering::Relaxed) {
                    data.fill(0.0);
                    return;
                }
                for sample in data.iter_mut() {
                    *sample = samples.get(pos).copied().unwrap_or(0.0);
                    pos += 1;
                }
                analyzer.feed(data, channels);
                if pos >= samples.len() {
                    // Fin de pista: se lo señalizamos al hilo de control
                    // (bandera atómica, segura de tocar desde el callback
                    // de tiempo real) para que detenga el stream y limpie
                    // el estado — este callback sigue pidiendo muestras
                    // que ya no existen y solo produciría silencio.
                    finished.store(true, Ordering::Relaxed);
                }
            },
            |err| log::error!("error en el stream de audio: {err}"),
            None,
        )
        .map_err(|e| crate::error::AudioError::OutputDevice(e.to_string()))?;

    stream
        .play()
        .map_err(|e| crate::error::AudioError::OutputDevice(e.to_string()))?;

    Ok(stream)
}

fn clear_spectrum(spectrum: &Mutex<Vec<f32>>) {
    spectrum
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clear();
}

fn run(
    rx: mpsc::Receiver<PlaybackCommand>,
    state: Arc<Mutex<PlaybackState>>,
    spectrum: Arc<Mutex<Vec<f32>>>,
) {
    // El `cpal::Stream` activo vive en esta variable local al hilo: nunca
    // cruza a otro hilo, así que no importa que no sea `Send` en algunos
    // backends.
    let mut current_stream: Option<cpal::Stream> = None;
    let paused = Arc::new(AtomicBool::new(false));
    let finished = Arc::new(AtomicBool::new(false));

    loop {
        // `recv_timeout` en vez de `recv()`: además de comandos explícitos
        // hay que reaccionar a que la pista actual termine sola (bandera
        // `finished`, puesta por el callback de audio), y ese evento no
        // llega por el canal.
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(PlaybackCommand::Play(path)) => {
                current_stream = None; // suelta/detiene el stream anterior
                paused.store(false, Ordering::Relaxed);
                finished.store(false, Ordering::Relaxed);
                clear_spectrum(&spectrum); // no dejar barras de la pista anterior
                // `start_stream` decodifica el archivo completo a memoria
                // antes de devolver el control; en una pista larga eso
                // puede tardar varios segundos. Se marca Loading ANTES de
                // esa llamada bloqueante para que quien esté sondeando
                // get_playback_state() lo vea de inmediato, no solo al
                // terminar.
                set_state(&state, PlaybackState::Loading);
                match start_stream(&path, Arc::clone(&paused), Arc::clone(&finished), Arc::clone(&spectrum)) {
                    Ok(stream) => {
                        current_stream = Some(stream);
                        set_state(&state, PlaybackState::Playing);
                    }
                    Err(err) => {
                        log::warn!("no se pudo iniciar la reproducción de {}: {err}", path.display());
                        set_state(&state, PlaybackState::Stopped);
                    }
                }
            }
            Ok(PlaybackCommand::Pause) => {
                if current_stream.is_some() {
                    paused.store(true, Ordering::Relaxed);
                    set_state(&state, PlaybackState::Paused);
                }
            }
            Ok(PlaybackCommand::Resume) => {
                if current_stream.is_some() {
                    paused.store(false, Ordering::Relaxed);
                    set_state(&state, PlaybackState::Playing);
                }
            }
            Ok(PlaybackCommand::Stop) => {
                current_stream = None;
                clear_spectrum(&spectrum);
                set_state(&state, PlaybackState::Stopped);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if current_stream.is_some() && finished.load(Ordering::Relaxed) {
                    current_stream = None;
                    clear_spectrum(&spectrum);
                    set_state(&state, PlaybackState::Stopped);
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn wait_until(player: &AudioPlayer, expected: PlaybackState, timeout: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if player.state() == expected {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    #[test]
    fn spawn_starts_in_stopped_state() {
        let player = AudioPlayer::spawn();
        assert_eq!(player.state(), PlaybackState::Stopped);
    }

    #[test]
    fn spawn_starts_with_an_empty_spectrum() {
        let player = AudioPlayer::spawn();
        assert!(player.spectrum().is_empty());
    }

    #[test]
    fn pause_resume_stop_without_active_playback_never_panic() {
        let player = AudioPlayer::spawn();
        player.pause();
        player.resume();
        player.stop();
        assert!(wait_until(&player, PlaybackState::Stopped, Duration::from_millis(200)));
    }

    #[test]
    fn playing_a_missing_file_leaves_state_stopped() {
        let player = AudioPlayer::spawn();
        player.play(PathBuf::from("/no/existe/track.flac"));
        assert!(wait_until(&player, PlaybackState::Stopped, Duration::from_millis(500)));
    }

    // Requiere un dispositivo de salida de audio real y funcional; se
    // excluye del `cargo test` normal y se corre a propósito con
    // `cargo test -- --ignored` en una máquina con audio.
    #[test]
    #[ignore]
    fn playing_a_real_wav_transitions_through_playing_and_paused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tone.wav");
        crate::test_support::write_test_wav(&path, 44_100, 44_100 * 2);

        let player = AudioPlayer::spawn();
        player.play(path);
        assert!(wait_until(&player, PlaybackState::Playing, Duration::from_secs(2)));

        // El analizador de espectro necesita acumular una ventana completa
        // (1024 frames) antes de publicar la primera barra; con 2s de tono
        // real sonando hay tiempo de sobra.
        let got_spectrum = {
            let start = Instant::now();
            let mut found = false;
            while start.elapsed() < Duration::from_secs(1) {
                if !player.spectrum().is_empty() {
                    found = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            found
        };
        assert!(got_spectrum, "se esperaba que el espectro publicara barras mientras suena audio real");

        player.pause();
        assert!(wait_until(&player, PlaybackState::Paused, Duration::from_secs(1)));

        player.stop();
        assert!(wait_until(&player, PlaybackState::Stopped, Duration::from_secs(1)));
        assert!(player.spectrum().is_empty(), "el espectro debe limpiarse al detener");
    }

    #[test]
    #[ignore]
    fn a_track_stops_by_itself_when_it_reaches_the_end() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("short.wav");
        // 0.3s: corto a propósito para no alargar la suite ignorada.
        crate::test_support::write_test_wav(&path, 44_100, 44_100 * 3 / 10);

        let player = AudioPlayer::spawn();
        player.play(path);
        assert!(wait_until(&player, PlaybackState::Playing, Duration::from_secs(2)));

        // Nadie llama a stop(): debe transicionar solo al terminar la pista.
        assert!(wait_until(&player, PlaybackState::Stopped, Duration::from_secs(3)));
        assert!(player.spectrum().is_empty());
    }
}
