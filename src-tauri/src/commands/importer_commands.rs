use std::path::PathBuf;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, State};

use crate::db::models::{AlbumSummary, ArtistSummary, Track};
use crate::db::queries;
use crate::error::{AppError, ImporterError, StatusCode};
use crate::importer;
use crate::state::AppState;

/// Cuánto esperar como mínimo entre dos eventos de progreso consecutivos.
/// Una biblioteca extensa puede tener decenas de miles de pistas: emitir
/// un evento IPC por archivo saturaría el puente Tauri↔WebView sin
/// aportar nada perceptible a la UI.
const PROGRESS_THROTTLE: Duration = Duration::from_millis(100);

/// Importa la biblioteca en `root_path` (module 8). El escaneo (I/O +
/// hashing de potencialmente miles de archivos) corre en un hilo de
/// bloqueo dedicado — normativa "la UI de Tauri jamás se bloquea" — y solo
/// el batch insert final (rápido, una sola transacción) toma el lock de la
/// conexión. El progreso (conteo total + archivo actual) se reporta vía
/// el evento `vitrola://import-progress`, con throttling; los hitos de
/// inicio/fin van por `vitrola://status` como códigos constantes.
#[tauri::command]
pub async fn import_library(
    app: AppHandle,
    state: State<'_, AppState>,
    root_path: String,
) -> Result<usize, AppError> {
    let _ = app.emit("vitrola://status", StatusCode::ImportStarted);

    let root = PathBuf::from(root_path);
    let progress_app = app.clone();

    let scanned = tauri::async_runtime::spawn_blocking(move || {
        let mut last_emit = Instant::now() - PROGRESS_THROTTLE;
        importer::scan_library_with_progress(&root, move |progress| {
            let is_last = progress.total == 0 || progress.scanned >= progress.total;
            if is_last || last_emit.elapsed() >= PROGRESS_THROTTLE {
                let _ = progress_app.emit("vitrola://import-progress", &progress);
                last_emit = Instant::now();
            }
        })
    })
    .await
    .map_err(|e| ImporterError::Io(std::io::Error::other(e.to_string())))??;

    let mut conn = state.db();
    let summary = importer::insert_scanned_tracks(&mut conn, &scanned)?;

    let _ = app.emit("vitrola://status", StatusCode::ImportComplete);
    Ok(summary.tracks_scanned)
}

#[tauri::command]
pub async fn get_tracks(state: State<'_, AppState>) -> Result<Vec<Track>, AppError> {
    Ok(queries::list_tracks(&state.db())?)
}

#[tauri::command]
pub async fn get_albums(state: State<'_, AppState>) -> Result<Vec<AlbumSummary>, AppError> {
    Ok(queries::list_albums_with_details(&state.db())?)
}

#[tauri::command]
pub async fn get_artists(state: State<'_, AppState>) -> Result<Vec<ArtistSummary>, AppError> {
    Ok(queries::list_artists_with_details(&state.db())?)
}

#[tauri::command]
pub async fn get_tracks_by_album(
    state: State<'_, AppState>,
    title: String,
) -> Result<Vec<Track>, AppError> {
    Ok(queries::list_tracks_by_album(&state.db(), &title)?)
}

#[tauri::command]
pub async fn get_tracks_by_artist(
    state: State<'_, AppState>,
    artist_id: i64,
) -> Result<Vec<Track>, AppError> {
    Ok(queries::list_tracks_by_artist(&state.db(), artist_id)?)
}
