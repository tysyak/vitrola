use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, StreamTrait};
use serde::{Deserialize, Serialize};

use super::decoder::decode_file;
use super::output::{default_output_device, matching_output_config};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaybackState {
    Stopped,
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
}

impl AudioPlayer {
    pub fn spawn() -> Self {
        let (tx, rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(PlaybackState::Stopped));
        let state_for_thread = Arc::clone(&state);

        std::thread::spawn(move || run(rx, state_for_thread));

        Self { tx, state }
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
}

fn set_state(state: &Mutex<PlaybackState>, value: PlaybackState) {
    *state.lock().unwrap_or_else(|p| p.into_inner()) = value;
}

fn start_stream(path: &Path, paused: Arc<AtomicBool>) -> Result<cpal::Stream, crate::error::AudioError> {
    let decoded = decode_file(path)?;
    let device = default_output_device()?;
    let config = matching_output_config(&device, decoded.spec)?;

    let samples = decoded.samples;
    let mut pos = 0usize;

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

fn run(rx: mpsc::Receiver<PlaybackCommand>, state: Arc<Mutex<PlaybackState>>) {
    // El `cpal::Stream` activo vive en esta variable local al hilo: nunca
    // cruza a otro hilo, así que no importa que no sea `Send` en algunos
    // backends.
    let mut current_stream: Option<cpal::Stream> = None;
    let paused = Arc::new(AtomicBool::new(false));

    while let Ok(cmd) = rx.recv() {
        match cmd {
            PlaybackCommand::Play(path) => {
                current_stream = None; // suelta/detiene el stream anterior
                paused.store(false, Ordering::Relaxed);
                match start_stream(&path, Arc::clone(&paused)) {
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
            PlaybackCommand::Pause => {
                if current_stream.is_some() {
                    paused.store(true, Ordering::Relaxed);
                    set_state(&state, PlaybackState::Paused);
                }
            }
            PlaybackCommand::Resume => {
                if current_stream.is_some() {
                    paused.store(false, Ordering::Relaxed);
                    set_state(&state, PlaybackState::Playing);
                }
            }
            PlaybackCommand::Stop => {
                current_stream = None;
                set_state(&state, PlaybackState::Stopped);
            }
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

        player.pause();
        assert!(wait_until(&player, PlaybackState::Paused, Duration::from_secs(1)));

        player.stop();
        assert!(wait_until(&player, PlaybackState::Stopped, Duration::from_secs(1)));
    }
}
