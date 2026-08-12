use std::path::PathBuf;

use tauri::State;

use crate::audio::{PlaybackState, TrackMetadata};
use crate::state::AppState;

/// `track_id`/`title`/... viajan aparte de `path` porque el motor de audio
/// no conoce la base de datos: son puramente informativos, usados por el
/// servicio MPRIS para mostrar título/artista/álbum/carátula en el widget
/// de medios del escritorio.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn play_track(
    state: State<AppState>,
    path: String,
    track_id: i64,
    title: String,
    artist: Option<String>,
    album: Option<String>,
    art_path: Option<String>,
    duration_seconds: Option<u32>,
) {
    let metadata = TrackMetadata {
        track_id,
        title,
        artist,
        album,
        art_path: art_path.map(PathBuf::from),
        duration_seconds,
    };
    state.audio.play(PathBuf::from(path), metadata);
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
