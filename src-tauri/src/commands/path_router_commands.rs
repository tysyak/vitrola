use tauri::{AppHandle, Manager, State};

use crate::error::AppError;
use crate::path_router::config::TemplatesConfig;
use crate::path_router::template::TrackContext;
use crate::path_router::{render_template, AppConfig};
use crate::state::AppState;

fn config_path(app: &AppHandle) -> Result<std::path::PathBuf, AppError> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| crate::error::PathRouterError::Io(std::io::Error::other(e.to_string())))?;
    Ok(dir.join("config.toml"))
}

#[tauri::command]
pub fn get_path_config(state: State<AppState>) -> Result<AppConfig, AppError> {
    Ok(state.config().clone())
}

#[tauri::command]
pub fn set_path_config(
    app: AppHandle,
    state: State<AppState>,
    config: AppConfig,
) -> Result<(), AppError> {
    config.save(&config_path(&app)?)?;
    *state.config_mut() = config;
    Ok(())
}

/// Plantillas de fábrica (ver `config/default_config.toml`), para el botón
/// "Restaurar predeterminado" de Ajustes — se leen del binario, no de lo
/// que el usuario tenga guardado, así siempre vuelve al valor de fábrica
/// aunque ya haya pisado el `config.toml` en disco alguna vez.
#[tauri::command]
pub fn get_default_templates() -> TemplatesConfig {
    AppConfig::defaults().templates
}

/// Renderiza una plantilla arbitraria contra datos de ejemplo, para que la
/// vista de Ajustes pueda previsualizar el resultado mientras el usuario
/// edita `config.toml` desde la GUI, antes de guardar.
#[tauri::command]
pub fn preview_path_template(state: State<AppState>, template: String) -> Result<String, AppError> {
    let config = state.config();
    let sample = TrackContext {
        artists: vec!["Pink Floyd".to_string()],
        album_artists: vec!["Pink Floyd".to_string()],
        album_title: Some("The Wall".to_string()),
        track_title: "Another Brick in the Wall".to_string(),
        album_track_num: Some(1),
        track_volume_num: None,
        explicit: false,
        playlist_name: Some("Favoritos".to_string()),
        list_pos: Some(1),
        mix_name: Some("Rock Clásico".to_string()),
    };
    Ok(render_template(&template, &config.delimiters, &sample))
}
