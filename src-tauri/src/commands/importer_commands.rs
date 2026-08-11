use std::path::PathBuf;

use tauri::{AppHandle, Emitter, State};

use crate::db::models::{Album, Artist, Track};
use crate::db::queries;
use crate::error::{AppError, ImporterError, StatusCode};
use crate::importer;
use crate::state::AppState;

/// Importa la biblioteca en `root_path` (module 8). El escaneo (I/O +
/// hashing de potencialmente miles de archivos) corre en un hilo de
/// bloqueo dedicado — normativa "la UI de Tauri jamás se bloquea" — y solo
/// el batch insert final (rápido, una sola transacción) toma el lock de la
/// conexión. El progreso se reporta vía eventos, nunca con strings.
#[tauri::command]
pub async fn import_library(
    app: AppHandle,
    state: State<'_, AppState>,
    root_path: String,
) -> Result<usize, AppError> {
    let _ = app.emit("furina://status", StatusCode::ImportStarted);

    let root = PathBuf::from(root_path);
    let scanned = tauri::async_runtime::spawn_blocking(move || importer::scan_library(&root))
        .await
        .map_err(|e| ImporterError::Io(std::io::Error::other(e.to_string())))??;

    let mut conn = state.db();
    let summary = importer::insert_scanned_tracks(&mut conn, &scanned)?;

    let _ = app.emit("furina://status", StatusCode::ImportComplete);
    Ok(summary.tracks_scanned)
}

#[tauri::command]
pub fn get_tracks(state: State<AppState>) -> Result<Vec<Track>, AppError> {
    Ok(queries::list_tracks(&state.db())?)
}

#[tauri::command]
pub fn get_albums(state: State<AppState>) -> Result<Vec<Album>, AppError> {
    Ok(queries::list_albums(&state.db())?)
}

#[tauri::command]
pub fn get_artists(state: State<AppState>) -> Result<Vec<Artist>, AppError> {
    Ok(queries::list_artists(&state.db())?)
}
