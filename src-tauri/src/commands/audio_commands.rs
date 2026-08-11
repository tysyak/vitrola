use std::path::PathBuf;

use tauri::State;

use crate::audio::PlaybackState;
use crate::state::AppState;

#[tauri::command]
pub fn play_track(state: State<AppState>, path: String) {
    state.audio.play(PathBuf::from(path));
}

#[tauri::command]
pub fn pause_playback(state: State<AppState>) {
    state.audio.pause();
}

#[tauri::command]
pub fn resume_playback(state: State<AppState>) {
    state.audio.resume();
}

#[tauri::command]
pub fn stop_playback(state: State<AppState>) {
    state.audio.stop();
}

/// Salta a `seconds` dentro de la pista actual (no hace nada si no hay
/// ninguna cargada).
#[tauri::command]
pub fn seek_playback(state: State<AppState>, seconds: f64) {
    state.audio.seek(seconds);
}

#[tauri::command]
pub fn get_playback_state(state: State<AppState>) -> PlaybackState {
    state.audio.state()
}

/// Segundos transcurridos desde el inicio de la pista actual, para pintar
/// una barra de progreso real.
#[tauri::command]
pub fn get_playback_position(state: State<AppState>) -> f64 {
    state.audio.position()
}

/// Barras del visualizador de espectro (module 5), pensadas para que el
/// frontend las sondee a ~30-60 fps con `requestAnimationFrame` mientras
/// dura la reproducción. Vacío si no hay nada sonando.
#[tauri::command]
pub fn get_audio_spectrum(state: State<AppState>) -> Vec<f32> {
    state.audio.spectrum()
}
