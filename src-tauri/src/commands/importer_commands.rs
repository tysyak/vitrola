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

/// Clave de `app_settings` con las carpetas raíz ya importadas (JSON,
/// lista de rutas absolutas) — lo que "Escanear biblioteca" vuelve a
/// recorrer sin preguntarle nada al usuario.
const LIBRARY_ROOTS_KEY: &str = "library_roots";

/// Importa la biblioteca en `root_path` (module 8) y la recuerda como raíz
/// para los reescaneos posteriores (`rescan_library`).
#[tauri::command]
pub async fn import_library(
    app: AppHandle,
    state: State<'_, AppState>,
    root_path: String,
) -> Result<usize, AppError> {
    let root = PathBuf::from(root_path);
    if !root.is_dir() {
        return Err(ImporterError::InvalidRoot.into());
    }
    let mut roots = load_library_roots(&state)?;
    roots.push(root.clone());
    save_library_roots(&state, &roots)?;

    import_roots(&app, &state, vec![root]).await
}

/// "Escanear biblioteca": vuelve a recorrer todas las carpetas ya
/// importadas más la ruta base de descargas (`download_base_path`), para
/// recoger lo que se haya agregado o cambiado en disco desde la última
/// vez. Las pistas existentes se actualizan en el lugar (`upsert_track`
/// por ruta), así que el registro de sincronización no se pierde: si el
/// hash cambió, la pista simplemente vuelve a figurar como pendiente.
#[tauri::command]
pub async fn rescan_library(app: AppHandle, state: State<'_, AppState>) -> Result<usize, AppError> {
    let mut roots = load_library_roots(&state)?;

    // Bibliotecas importadas antes de que existiera `library_roots`: la
    // raíz se infiere del ancestro común de las pistas que ya hay, y se
    // persiste para no volver a adivinarla.
    if roots.is_empty() {
        let tracks = queries::list_tracks(&state.db())?;
        if let Some(root) = common_ancestor(tracks.iter().map(|t| PathBuf::from(&t.file_path))) {
            roots.push(root);
        }
    }

    let download_base = state.config().download_base_path_expanded();
    if download_base.is_dir() {
        roots.push(download_base);
    }

    let roots = normalize_roots(roots);
    save_library_roots(&state, &roots)?;

    if roots.is_empty() {
        return Err(ImporterError::InvalidRoot.into());
    }
    import_roots(&app, &state, roots).await
}

/// Escanea cada raíz en un hilo de bloqueo dedicado — normativa "la UI de
/// Tauri jamás se bloquea" — y solo el batch insert final (rápido, una
/// sola transacción por raíz) toma el lock de la conexión. El progreso
/// (conteo total + archivo actual) se reporta vía el evento
/// `vitrola://import-progress`, con throttling; los hitos de inicio/fin
/// van por `vitrola://status` como códigos constantes.
async fn import_roots(app: &AppHandle, state: &State<'_, AppState>, roots: Vec<PathBuf>) -> Result<usize, AppError> {
    let _ = app.emit("vitrola://status", StatusCode::ImportStarted);

    let mut total = 0;
    for root in roots {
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
        total += importer::insert_scanned_tracks(&mut conn, &scanned)?.tracks_scanned;
    }

    let _ = app.emit("vitrola://status", StatusCode::ImportComplete);
    Ok(total)
}

fn load_library_roots(state: &State<'_, AppState>) -> Result<Vec<PathBuf>, AppError> {
    let raw = queries::get_setting(&state.db(), LIBRARY_ROOTS_KEY)?;
    Ok(raw
        .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
        .unwrap_or_default()
        .into_iter()
        .map(PathBuf::from)
        .collect())
}

fn save_library_roots(state: &State<'_, AppState>, roots: &[PathBuf]) -> Result<(), AppError> {
    let roots = normalize_roots(roots.to_vec());
    let as_strings: Vec<String> = roots.iter().map(|r| r.to_string_lossy().into_owned()).collect();
    let json = serde_json::to_string(&as_strings).map_err(|e| ImporterError::Io(std::io::Error::other(e)))?;
    queries::set_setting(&state.db(), LIBRARY_ROOTS_KEY, &json)?;
    Ok(())
}

/// Quita duplicados, carpetas que ya no existen y las que están dentro de
/// otra raíz (escanear `~/Música` ya cubre `~/Música/Rock`).
fn normalize_roots(roots: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut existing: Vec<PathBuf> = roots.into_iter().filter(|r| r.is_dir()).collect();
    existing.sort();
    existing.dedup();
    let mut result: Vec<PathBuf> = Vec::new();
    for root in existing {
        if !result.iter().any(|kept| root.starts_with(kept)) {
            result.push(root);
        }
    }
    result
}

/// Carpeta más profunda que contiene a todos los archivos. `None` si no
/// hay archivos o si el ancestro común es demasiado amplio (la raíz del
/// sistema o el home entero), que reescanear sería recorrer el disco.
fn common_ancestor(paths: impl Iterator<Item = PathBuf>) -> Option<PathBuf> {
    let mut ancestor: Option<PathBuf> = None;
    for path in paths {
        let dir = path.parent()?.to_path_buf();
        ancestor = Some(match ancestor {
            None => dir,
            Some(current) => {
                let mut candidate = current;
                while !dir.starts_with(&candidate) {
                    candidate = candidate.parent()?.to_path_buf();
                }
                candidate
            }
        });
    }
    let ancestor = ancestor?;
    let home = directories::UserDirs::new().map(|u| u.home_dir().to_path_buf());
    let too_broad = ancestor.parent().is_none() || home.as_deref() == Some(ancestor.as_path());
    (!too_broad).then_some(ancestor)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_ancestor_is_the_deepest_shared_folder() {
        let paths = [
            "/srv/musica/AC⁄DC/Rock or Bust/01.flac",
            "/srv/musica/Poison/Open Up/02.flac",
        ];
        assert_eq!(common_ancestor(paths.iter().map(PathBuf::from)), Some(PathBuf::from("/srv/musica")));
    }

    #[test]
    fn common_ancestor_refuses_the_filesystem_root() {
        let paths = ["/a/x.flac", "/b/y.flac"];
        assert_eq!(common_ancestor(paths.iter().map(PathBuf::from)), None);
        assert_eq!(common_ancestor(std::iter::empty()), None);
    }

    #[test]
    fn nested_roots_are_collapsed_into_their_parent() {
        let dir = tempfile::tempdir().unwrap();
        let parent = dir.path().to_path_buf();
        let child = parent.join("Rock");
        std::fs::create_dir(&child).unwrap();
        let missing = parent.join("no-existe");

        assert_eq!(normalize_roots(vec![child, parent.clone(), missing, parent.clone()]), vec![parent]);
    }
}
