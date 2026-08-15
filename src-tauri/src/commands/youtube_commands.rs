use tauri::{AppHandle, Emitter, State};

use crate::db::models::{DownloadMode, Track};
use crate::db::queries::{self, NewYoutubeTrack};
use crate::error::{AppError, StatusCode};
use crate::state::AppState;
use crate::youtube::{self, YoutubeProbeResult};

/// Analiza `url` (module YouTube): no descarga nada, solo resuelve si es un
/// video suelto o una lista y, en ese caso, lista sus entradas. Corre contra
/// la señal de `cancel_youtube_probe`: si el usuario cancela antes de que
/// yt-dlp responda, el `select!` dropea la rama de `probe_url` — y como
/// esa rama tiene `kill_on_drop` (ver `youtube::run_with_timeout`), el
/// proceso de yt-dlp muere con ella en vez de quedar corriendo de fondo.
#[tauri::command]
pub async fn probe_youtube_url(state: State<'_, AppState>, url: String) -> Result<YoutubeProbeResult, AppError> {
    let ytdlp_binary = state.config().paths.path_binary_ytdlp.clone();
    let cancelled = state.start_youtube_probe();

    let result = tokio::select! {
        result = youtube::probe_url(std::path::Path::new(&ytdlp_binary), &url) => result,
        _ = cancelled.notified() => Err(crate::error::YoutubeError::Cancelled),
    };

    state.finish_youtube_probe();
    Ok(result?)
}

/// Resuelve la URL directa del mejor audio de `url` para "preoír" antes de
/// decidir descargar — no baja ni guarda nada en disco.
#[tauri::command]
pub async fn get_youtube_preview_url(state: State<'_, AppState>, url: String) -> Result<String, AppError> {
    let ytdlp_binary = state.config().paths.path_binary_ytdlp.clone();
    Ok(youtube::resolve_audio_stream_url(std::path::Path::new(&ytdlp_binary), &url).await?)
}

/// Cancela el análisis en curso, si hay uno. No hace nada si ya terminó.
#[tauri::command]
pub fn cancel_youtube_probe(state: State<AppState>) {
    state.cancel_youtube_probe();
}

/// Descarga `video_id` en el modo/calidad elegidos, la registra en
/// `youtube_tracks` y devuelve ya aplanada a [`Track`] (mismo shape que las
/// pistas locales, ver `db::models::TrackOrigin`) para que el frontend
/// pueda reproducirla/encolarla con el código existente.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn download_youtube_track(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
    video_id: String,
    title: String,
    uploader: Option<String>,
    thumbnail_url: Option<String>,
    mode: DownloadMode,
    quality: String,
) -> Result<Track, AppError> {
    let ytdlp_binary = state.config().paths.path_binary_ytdlp.clone();
    let download_dir = state.config().paths.youtube_download_path.clone();
    let _ = app.emit("vitrola://status", StatusCode::YoutubeDownloadStarted);

    let downloaded = youtube::download_track(
        std::path::Path::new(&ytdlp_binary),
        &url,
        &video_id,
        mode,
        &quality,
        thumbnail_url.as_deref(),
        download_dir.as_deref(),
    )
    .await?;

    let local_cache_path = downloaded.file_path.to_string_lossy().into_owned();
    let thumbnail_path = downloaded
        .thumbnail_path
        .map(|p| p.to_string_lossy().into_owned());

    let id = queries::insert_youtube_track(
        &state.db(),
        &NewYoutubeTrack {
            video_id: &video_id,
            title: &title,
            uploader: uploader.as_deref(),
            duration_seconds: None,
            thumbnail_path: thumbnail_path.as_deref(),
            mode,
            quality: &quality,
            local_cache_path: &local_cache_path,
            source_url: &url,
        },
    )?;

    // Precarga los tags con los keywords del creador (module YouTube); no es
    // fatal si falla, el usuario igual puede editarlos a mano después.
    if !downloaded.tags.is_empty() {
        let _ = queries::set_video_tags(&state.db(), &video_id, &downloaded.tags);
    }

    let _ = app.emit("vitrola://status", StatusCode::YoutubeDownloadComplete);

    Ok(queries::get_youtube_track_by_id(&state.db(), id)?.ok_or_else(|| {
        crate::error::YoutubeError::Parse("la pista recién descargada no se encontró en la base de datos".into())
    })?)
}

#[tauri::command]
pub async fn get_youtube_tracks(state: State<'_, AppState>) -> Result<Vec<Track>, AppError> {
    Ok(queries::list_youtube_tracks(&state.db())?)
}

/// Ruta efectiva donde caen las descargas ahora mismo — la elegida en
/// Ajustes, o si no se configuró ninguna, la caché por defecto
/// (`~/.cache/vitrola/youtube`). Solo para mostrarle al usuario dónde están
/// sus descargas; no forma parte de `AppConfig` porque no es algo que se
/// guarde, se deriva.
#[tauri::command]
pub fn get_youtube_download_dir(state: State<AppState>) -> Result<String, AppError> {
    let override_path = state.config().paths.youtube_download_path.clone();
    let dir = youtube::cache::cache_dir(override_path.as_deref())?;
    Ok(dir.to_string_lossy().into_owned())
}

/// Borra la fila y, si existen, el archivo cacheado y su miniatura. No
/// falla si los archivos ya no están en disco (borrado manual, caché
/// limpiada por el usuario) — solo se preocupa de que la fila desaparezca.
#[tauri::command]
pub async fn delete_youtube_track(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    if let Some((local_cache_path, thumbnail_path)) =
        queries::get_youtube_track_cache_paths(&state.db(), id)?
    {
        let _ = std::fs::remove_file(local_cache_path);
        if let Some(thumbnail_path) = thumbnail_path {
            let _ = std::fs::remove_file(thumbnail_path);
        }
    }
    queries::delete_youtube_track(&state.db(), id)?;
    Ok(())
}

/// Vuelve a consultarle a yt-dlp la URL original de la pista para saber si
/// el video sigue disponible. `Ok(())` significa disponible; un
/// `ERR_YOUTUBE_VIDEO_UNAVAILABLE` significa que ya no existe (privado,
/// eliminado, cuenta dada de baja) — el frontend le ofrece al usuario
/// eliminarla de la biblioteca en ese caso. Cualquier otro error (sin red,
/// yt-dlp no encontrado) no implica que el video haya desaparecido.
#[tauri::command]
pub async fn check_youtube_track_availability(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    let source_url = queries::get_youtube_track_source_url(&state.db(), id)?.ok_or_else(|| {
        crate::error::YoutubeError::Parse("la pista de YouTube no existe".into())
    })?;
    let ytdlp_binary = state.config().paths.path_binary_ytdlp.clone();
    youtube::probe_url(std::path::Path::new(&ytdlp_binary), &source_url).await?;
    Ok(())
}

#[tauri::command]
pub async fn get_video_tags(
    state: State<'_, AppState>,
    video_id: String,
) -> Result<Vec<String>, AppError> {
    Ok(queries::get_video_tags(&state.db(), &video_id)?)
}

#[tauri::command]
pub async fn set_video_tags(
    state: State<'_, AppState>,
    video_id: String,
    tags: Vec<String>,
) -> Result<(), AppError> {
    Ok(queries::set_video_tags(&state.db(), &video_id, &tags)?)
}
