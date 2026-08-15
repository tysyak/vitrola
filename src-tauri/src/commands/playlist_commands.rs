use tauri::State;

use crate::db::models::{Playlist, PlaylistItemTrack, PlaylistSummary, Track};
use crate::db::queries;
use crate::error::AppError;
use crate::state::AppState;

/// Crea una playlist con nombre obligatorio y único (module de playlists) y
/// sus tags iniciales; devuelve el id recién creado.
#[tauri::command]
pub async fn create_playlist(
    state: State<'_, AppState>,
    name: String,
    tags: Vec<String>,
) -> Result<i64, AppError> {
    Ok(queries::create_playlist(&state.db(), &name, &tags)?)
}

#[tauri::command]
pub async fn get_playlists(state: State<'_, AppState>) -> Result<Vec<PlaylistSummary>, AppError> {
    Ok(queries::list_playlists(&state.db())?)
}

#[tauri::command]
pub async fn get_playlist(
    state: State<'_, AppState>,
    playlist_id: i64,
) -> Result<Option<Playlist>, AppError> {
    Ok(queries::get_playlist(&state.db(), playlist_id)?)
}

/// Pistas de la playlist ya resueltas a [`Track`] (local o de YouTube) para
/// "Reproducir todo" → `playFromQueue`, sin que el frontend necesite saber
/// nada sobre orígenes.
#[tauri::command]
pub async fn get_playlist_tracks(
    state: State<'_, AppState>,
    playlist_id: i64,
) -> Result<Vec<Track>, AppError> {
    Ok(queries::get_playlist_tracks(&state.db(), playlist_id)?)
}

/// Igual que [`get_playlist_tracks`] pero con el id de cada fila de
/// `playlist_items`, para la UI de edición (quitar/reordenar un ítem
/// puntual).
#[tauri::command]
pub async fn get_playlist_items(
    state: State<'_, AppState>,
    playlist_id: i64,
) -> Result<Vec<PlaylistItemTrack>, AppError> {
    Ok(queries::get_playlist_items(&state.db(), playlist_id)?)
}

/// Agrega una pista al final de la playlist. `source` es `"local"` o
/// `"youtube"`; `source_track_id` es el id en `tracks`/`youtube_tracks`
/// según corresponda.
#[tauri::command]
pub async fn add_track_to_playlist(
    state: State<'_, AppState>,
    playlist_id: i64,
    source: String,
    source_track_id: i64,
) -> Result<i64, AppError> {
    Ok(queries::add_track_to_playlist(
        &state.db(),
        playlist_id,
        &source,
        source_track_id,
    )?)
}

#[tauri::command]
pub async fn remove_playlist_item(state: State<'_, AppState>, item_id: i64) -> Result<(), AppError> {
    Ok(queries::remove_playlist_item(&state.db(), item_id)?)
}

#[tauri::command]
pub async fn reorder_playlist_items(
    state: State<'_, AppState>,
    ordered_item_ids: Vec<i64>,
) -> Result<(), AppError> {
    Ok(queries::reorder_playlist_items(&state.db(), &ordered_item_ids)?)
}

#[tauri::command]
pub async fn set_playlist_tags(
    state: State<'_, AppState>,
    playlist_id: i64,
    tags: Vec<String>,
) -> Result<(), AppError> {
    Ok(queries::set_playlist_tags(&state.db(), playlist_id, &tags)?)
}

#[tauri::command]
pub async fn delete_playlist(state: State<'_, AppState>, playlist_id: i64) -> Result<(), AppError> {
    Ok(queries::delete_playlist(&state.db(), playlist_id)?)
}
