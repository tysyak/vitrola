use tauri::{AppHandle, Emitter, State};

use crate::db::models::Device;
use crate::db::queries;
use crate::error::{AppError, StatusCode, SyncError};
use crate::state::AppState;
use crate::sync::{plan_device_sync, SyncPlanEntry};

#[tauri::command]
pub async fn list_sync_targets(state: State<'_, AppState>) -> Result<Vec<Device>, AppError> {
    Ok(queries::list_devices(&state.db())?)
}

/// Transferencia Delta (module 2): qué pistas ya están al día en el
/// dispositivo y cuáles necesitarían (re)sincronizarse. No requiere el
/// dispositivo conectado — compara hashes en la base de datos.
#[tauri::command]
pub async fn preview_sync_plan(
    state: State<'_, AppState>,
    device_id: i64,
) -> Result<Vec<SyncPlanEntry>, AppError> {
    Ok(plan_device_sync(&state.db(), device_id)?)
}

/// Todavía no implementado: la transferencia real vía ADB/MTP requiere un
/// dispositivo Android conectado. Emite un evento de estado en vez de
/// bloquear la UI esperando algo que esta primera pasada no completa.
#[tauri::command]
pub fn sync_device(app: AppHandle, _device_id: i64) -> Result<(), AppError> {
    let _ = app.emit("vitrola://status", StatusCode::SyncNotImplemented);
    Err(SyncError::NotImplemented("sync_device").into())
}
