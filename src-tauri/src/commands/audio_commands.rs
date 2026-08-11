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

#[tauri::command]
pub fn get_playback_state(state: State<AppState>) -> PlaybackState {
    state.audio.state()
}

/// Barras del visualizador de espectro (module 5), pensadas para que el
/// frontend las sondee a ~30-60 fps con `requestAnimationFrame` mientras
/// dura la reproducción. Vacío si no hay nada sonando.
#[tauri::command]
pub fn get_audio_spectrum(state: State<AppState>) -> Vec<f32> {
    state.audio.spectrum()
}
