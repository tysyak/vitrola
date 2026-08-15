use std::path::PathBuf;

use tauri::State;

use crate::audio::output::{list_output_devices, OutputDeviceInfo};
use crate::audio::{PlaybackState, TrackMetadata};
use crate::db::queries;
use crate::error::AppError;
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

/// Duración real de la pista actual según el propio decodificador (ver
/// `OpenedTrack::total_duration_seconds`), no la que trae la biblioteca
/// importada — esta última puede faltar o ser 0 en algunos archivos VBR
/// sin cabecera Xing/VBRI válida. `None` hasta que el motor de audio haya
/// terminado de abrir el contenedor.
#[tauri::command]
pub fn get_playback_duration(state: State<AppState>) -> Option<u32> {
    state.audio.metadata().and_then(|m| m.duration_seconds)
}

/// Ganancia de salida actual (0.0 a 1.0). Se restaura al valor persistido
/// en `app_settings` al arrancar la app (ver `lib.rs`), así que esto es la
/// fuente de verdad en caliente, no la que hay que consultar para saber
/// qué había la última vez que se cerró la app.
#[tauri::command]
pub fn get_volume(state: State<AppState>) -> f32 {
    state.audio.volume()
}

/// Fija la ganancia de salida y la persiste en `app_settings` para que se
/// restaure la próxima vez que arranque la app (mismo patrón que
/// locale/theme en `settings_commands`).
#[tauri::command]
pub async fn set_volume(state: State<'_, AppState>, volume: f32) -> Result<(), AppError> {
    state.audio.set_volume(volume);
    queries::set_setting(&state.db(), "volume", &state.audio.volume().to_string())?;
    Ok(())
}

/// Dispositivos de salida disponibles (Windows/WASAPI y Linux/ALSA), para
/// el selector de Ajustes. Lista vacía si el host no tiene ninguno o no
/// puede enumerarlos — no es un error, ver `audio::output::list_output_devices`.
#[tauri::command]
pub fn get_output_devices(_state: State<AppState>) -> Vec<OutputDeviceInfo> {
    list_output_devices()
}

/// Id del dispositivo de salida elegido, o `None` para el default del
/// sistema. Se restaura al valor persistido en `app_settings` al arrancar
/// la app (ver `lib.rs`), así que esto es la fuente de verdad en caliente.
#[tauri::command]
pub fn get_output_device(state: State<AppState>) -> Option<String> {
    state.audio.output_device()
}

/// Fija el dispositivo de salida (por su id de `cpal`) y lo persiste en
/// `app_settings`. `device_id: None` vuelve al default del sistema. Si hay
/// una pista sonando, el cambio se aplica de inmediato (ver
/// `AudioPlayer::set_output_device`).
#[tauri::command]
pub async fn set_output_device(
    state: State<'_, AppState>,
    device_id: Option<String>,
) -> Result<(), AppError> {
    state.audio.set_output_device(device_id.clone());
    match device_id {
        Some(id) => queries::set_setting(&state.db(), "output_device", &id)?,
        None => queries::delete_setting(&state.db(), "output_device")?,
    }
    Ok(())
}
