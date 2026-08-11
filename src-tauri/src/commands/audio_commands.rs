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
