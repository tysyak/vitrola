use tauri::State;

use crate::db::queries;
use crate::error::AppError;
use crate::state::AppState;

#[tauri::command]
pub async fn get_locale(state: State<'_, AppState>) -> Result<String, AppError> {
    let conn = state.db();
    Ok(queries::get_setting(&conn, "locale")?.unwrap_or_else(|| "es".to_string()))
}

#[tauri::command]
pub async fn set_locale(state: State<'_, AppState>, locale: String) -> Result<(), AppError> {
    let conn = state.db();
    queries::set_setting(&conn, "locale", &locale)?;
    Ok(())
}

#[tauri::command]
pub async fn get_theme(state: State<'_, AppState>) -> Result<String, AppError> {
    let conn = state.db();
    Ok(queries::get_setting(&conn, "theme")?.unwrap_or_else(|| "ocean".to_string()))
}

#[tauri::command]
pub async fn set_theme(state: State<'_, AppState>, theme: String) -> Result<(), AppError> {
    let conn = state.db();
    queries::set_setting(&conn, "theme", &theme)?;
    Ok(())
}
