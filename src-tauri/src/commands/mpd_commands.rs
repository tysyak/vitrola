use tauri::State;

use crate::db::queries;
use crate::error::AppError;
use crate::mpd::{MpdAlbumSummary, MpdArtistSummary, MpdConnectionState, MpdSong, MpdStatus};
use crate::state::AppState;

/// Vista de la config guardada expuesta al frontend — la contraseña real
/// nunca cruza el IPC, solo si hay una guardada o no (para poder mostrar
/// "Dejar en blanco para no cambiar" en el formulario en vez de una vacía
/// que el usuario podría confundir con "no hay contraseña").
#[derive(serde::Serialize)]
pub struct MpdConfigView {
    pub host: Option<String>,
    pub port: Option<u16>,
    pub has_password: bool,
}

/// Conecta con la config guardada la primera vez que el usuario entra a la
/// sección MPD (ver `Mpd.svelte::onMount`) — deliberadamente no se hace al
/// arrancar toda la app: conectar y emitir el primer `status`/cola tan
/// cerca del arranque competía con Tauri terminando de crear la ventana.
/// Idempotente: si ya hay una config activa en `MpdClient` (venga de acá o
/// de un `set_mpd_config` explícito), no hace nada.
#[tauri::command]
pub async fn ensure_mpd_connected(state: State<'_, AppState>) -> Result<(), AppError> {
    if state.mpd.connection_config().is_some() {
        return Ok(());
    }
    // No fusionar en `if let Some(host) = queries::get_setting(&state.db(), ...)`:
    // el `MutexGuard` de `state.db()` como scrutinee de un `if let` vive
    // durante todo el cuerpo del if (extensión de temporales de Rust), y ese
    // cuerpo vuelve a llamar `state.db()` — mismo hilo, mismo Mutex no
    // reentrante, deadlock permanente que nunca libera el lock (bloqueaba
    // toda la app, incluso comandos sin relación con MPD).
    let host = queries::get_setting(&state.db(), "mpd_host")?;
    if let Some(host) = host {
        let port = queries::get_setting(&state.db(), "mpd_port")?
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(6600);
        let password = queries::get_setting(&state.db(), "mpd_password")?;
        state.mpd.set_connection(host, port, password);
    }
    Ok(())
}

#[tauri::command]
pub async fn get_mpd_config(state: State<'_, AppState>) -> Result<MpdConfigView, AppError> {
    let host = queries::get_setting(&state.db(), "mpd_host")?;
    let port = queries::get_setting(&state.db(), "mpd_port")?.and_then(|p| p.parse::<u16>().ok());
    let has_password = queries::get_setting(&state.db(), "mpd_password")?.is_some();
    Ok(MpdConfigView { host, port, has_password })
}

/// Guarda host/puerto/contraseña y reconecta con la config nueva de
/// inmediato (ver `MpdClient::set_connection`). `password` es tri-estado:
/// `None` no toca la contraseña ya guardada (así editar solo el host no
/// obliga a reescribirla), `Some("")` la borra, `Some(pw)` la reemplaza.
#[tauri::command]
pub async fn set_mpd_config(
    state: State<'_, AppState>,
    host: String,
    port: u16,
    password: Option<String>,
) -> Result<(), AppError> {
    queries::set_setting(&state.db(), "mpd_host", &host)?;
    queries::set_setting(&state.db(), "mpd_port", &port.to_string())?;
    match password.as_deref() {
        None => {}
        Some("") => queries::delete_setting(&state.db(), "mpd_password")?,
        Some(pw) => queries::set_setting(&state.db(), "mpd_password", pw)?,
    }
    let stored_password = queries::get_setting(&state.db(), "mpd_password")?;
    state.mpd.set_connection(host, port, stored_password);
    Ok(())
}

/// Olvida la conexión configurada: borra los 3 ajustes y le pide al
/// cliente que corte lo que tenga abierto sin intentar reconectar.
#[tauri::command]
pub async fn disconnect_mpd(state: State<'_, AppState>) -> Result<(), AppError> {
    queries::delete_setting(&state.db(), "mpd_host")?;
    queries::delete_setting(&state.db(), "mpd_port")?;
    queries::delete_setting(&state.db(), "mpd_password")?;
    state.mpd.clear_connection();
    Ok(())
}

#[tauri::command]
pub async fn get_mpd_connection_state(state: State<'_, AppState>) -> Result<MpdConnectionState, ()> {
    Ok(state.mpd.connection_state())
}

#[tauri::command]
pub async fn get_mpd_status(state: State<'_, AppState>) -> Result<MpdStatus, AppError> {
    Ok(state.mpd.status().await?)
}

#[tauri::command]
pub async fn get_mpd_current_song(state: State<'_, AppState>) -> Result<Option<MpdSong>, AppError> {
    Ok(state.mpd.current_song().await?)
}

#[tauri::command]
pub async fn get_mpd_queue(state: State<'_, AppState>) -> Result<Vec<MpdSong>, AppError> {
    Ok(state.mpd.queue().await?)
}

#[tauri::command]
pub async fn mpd_play(state: State<'_, AppState>) -> Result<(), AppError> {
    Ok(state.mpd.play().await?)
}

#[tauri::command]
pub async fn mpd_play_id(state: State<'_, AppState>, song_id: u32) -> Result<(), AppError> {
    Ok(state.mpd.play_id(song_id).await?)
}

#[tauri::command]
pub async fn mpd_pause(state: State<'_, AppState>) -> Result<(), AppError> {
    Ok(state.mpd.pause().await?)
}

#[tauri::command]
pub async fn mpd_resume(state: State<'_, AppState>) -> Result<(), AppError> {
    Ok(state.mpd.resume().await?)
}

#[tauri::command]
pub async fn mpd_stop(state: State<'_, AppState>) -> Result<(), AppError> {
    Ok(state.mpd.stop().await?)
}

#[tauri::command]
pub async fn mpd_next(state: State<'_, AppState>) -> Result<(), AppError> {
    Ok(state.mpd.next().await?)
}

#[tauri::command]
pub async fn mpd_previous(state: State<'_, AppState>) -> Result<(), AppError> {
    Ok(state.mpd.previous().await?)
}

#[tauri::command]
pub async fn mpd_seek(state: State<'_, AppState>, seconds: f64) -> Result<(), AppError> {
    Ok(state.mpd.seek(seconds).await?)
}

#[tauri::command]
pub async fn mpd_set_volume(state: State<'_, AppState>, volume: u8) -> Result<(), AppError> {
    Ok(state.mpd.set_volume(volume).await?)
}

#[tauri::command]
pub async fn mpd_set_random(state: State<'_, AppState>, enabled: bool) -> Result<(), AppError> {
    Ok(state.mpd.set_random(enabled).await?)
}

#[tauri::command]
pub async fn mpd_set_repeat(state: State<'_, AppState>, enabled: bool) -> Result<(), AppError> {
    Ok(state.mpd.set_repeat(enabled).await?)
}

#[tauri::command]
pub async fn mpd_search(state: State<'_, AppState>, query: String) -> Result<Vec<MpdSong>, AppError> {
    Ok(state.mpd.search(query).await?)
}

/// Devuelve el id de cola (`songid`) que MPD le asignó a lo recién
/// agregado.
#[tauri::command]
pub async fn mpd_add_to_queue(state: State<'_, AppState>, uri: String) -> Result<u32, AppError> {
    Ok(state.mpd.add_to_queue(uri).await?)
}

#[tauri::command]
pub async fn mpd_remove_from_queue(state: State<'_, AppState>, song_id: u32) -> Result<(), AppError> {
    Ok(state.mpd.remove_from_queue(song_id).await?)
}

#[tauri::command]
pub async fn mpd_clear_queue(state: State<'_, AppState>) -> Result<(), AppError> {
    Ok(state.mpd.clear_queue().await?)
}

/// Agrega toda la biblioteca de MPD a la cola (equivalente a `mpc listall
/// | mpc add`, en un solo comando del lado de MPD).
#[tauri::command]
pub async fn mpd_add_all(state: State<'_, AppState>) -> Result<(), AppError> {
    Ok(state.mpd.add_all().await?)
}

#[tauri::command]
pub async fn mpd_shuffle(state: State<'_, AppState>) -> Result<(), AppError> {
    Ok(state.mpd.shuffle().await?)
}

/// Carátula de `uri` (embebida en el archivo, o de carpeta como respaldo
/// — ver `mpd::art`), cacheada en disco. `None` si no hay conexión
/// configurada o la canción no tiene carátula; ninguno de los dos casos
/// es un error.
#[tauri::command]
pub async fn get_mpd_art(state: State<'_, AppState>, uri: String) -> Result<Option<String>, AppError> {
    let Some(config) = state.mpd.connection_config() else {
        return Ok(None);
    };
    // Limita cuántas conexiones de carátula se abren a la vez (ver el
    // doc-comment de `AppState::mpd_art_semaphore`) — una cola con miles
    // de canciones reales monta esa misma cantidad de `MpdArt` de golpe.
    let _permit = state.mpd_art_semaphore.clone().acquire_owned().await.ok();
    let result = tokio::task::spawn_blocking(move || crate::mpd::art::fetch_and_cache(&config, &uri))
        .await
        .map_err(|_| crate::error::MpdError::Io(std::io::Error::other("tarea de carátula cancelada")))?;
    let path = result?;
    Ok(path.map(|p| p.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn get_mpd_albums(state: State<'_, AppState>) -> Result<Vec<MpdAlbumSummary>, AppError> {
    Ok(state.mpd.list_albums().await?)
}

#[tauri::command]
pub async fn get_mpd_artists(state: State<'_, AppState>) -> Result<Vec<MpdArtistSummary>, AppError> {
    Ok(state.mpd.list_artists().await?)
}

#[tauri::command]
pub async fn get_mpd_album_songs(state: State<'_, AppState>, album: String) -> Result<Vec<MpdSong>, AppError> {
    Ok(state.mpd.songs_by_album(album).await?)
}

#[tauri::command]
pub async fn get_mpd_artist_songs(state: State<'_, AppState>, artist: String) -> Result<Vec<MpdSong>, AppError> {
    Ok(state.mpd.songs_by_artist(artist).await?)
}
