use tauri::{AppHandle, Emitter, State};

use crate::db::models::Device;
use crate::db::queries;
#[cfg(not(target_os = "linux"))]
use crate::error::StatusCode;
use crate::error::{AppError, SyncError};
use crate::state::AppState;
use crate::sync::{marker, plan_device_sync, SyncPlanEntry};

/// Dispositivo ya conectado, sea cual sea el transporte que resultó
/// disponible al sincronizar (module 2, "arbitraje de transporte") — el
/// resto de `sync_device`/`adopt_existing_files` trata los dos casos con
/// un `match` de dos brazos en vez de una abstracción por trait, porque
/// `libmtp_rs`/`adb_client` no comparten forma alguna en su API real.
#[cfg(target_os = "linux")]
enum ActiveDevice {
    Mtp(libmtp_rs::device::MtpDevice),
    Adb(adb_client::usb::ADBUSBDevice),
}

#[cfg(target_os = "linux")]
fn temp_marker_path() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("vitrola-marker-{}-{:?}.txt", std::process::id(), std::time::Instant::now()))
}

/// Lee el marcador (`marker::marker_path`) del dispositivo ya conectado,
/// vía un archivo temporal (ni MTP ni ADB exponen pull-a-buffer, solo
/// pull-a-archivo) — `None` si no se pudo leer (dispositivo sin marcador
/// todavía, o cualquier otro error: no es razón para abortar el arbitraje,
/// solo para descartar este candidato).
#[cfg(target_os = "linux")]
fn read_marker(active: &mut ActiveDevice, target_dir: &str) -> Option<String> {
    let remote = marker::marker_path(target_dir);
    let tmp = temp_marker_path();
    let pulled = match active {
        ActiveDevice::Mtp(device) => crate::sync::mtp::pull_file_from_device(device, &remote, &tmp).is_ok(),
        ActiveDevice::Adb(device) => crate::sync::adb::pull_file_from_device(device, &remote, &tmp).is_ok(),
    };
    let content = pulled.then(|| std::fs::read_to_string(&tmp).ok()).flatten();
    let _ = std::fs::remove_file(&tmp);
    content.map(|s| s.trim().to_string())
}

/// Escribe el marcador en el dispositivo ya conectado — usado tanto al
/// registrar (marcador nuevo) como al "hacer catch-up" de un dispositivo
/// registrado antes de que existiera esta funcionalidad (ver
/// `connect_matching`).
#[cfg(target_os = "linux")]
fn write_marker(active: &mut ActiveDevice, target_dir: &str, marker_id: &str) -> Result<(), SyncError> {
    let remote = marker::marker_path(target_dir);
    let tmp = temp_marker_path();
    std::fs::write(&tmp, marker_id).map_err(|e| SyncError::Mtp(e.to_string()))?;
    let result = match active {
        ActiveDevice::Mtp(device) => crate::sync::mtp::push_file_to_device(&tmp, device, &remote),
        ActiveDevice::Adb(device) => crate::sync::adb::push_file_to_device(&tmp, device, &remote),
    };
    let _ = std::fs::remove_file(&tmp);
    result
}

/// Arbitraje de transporte: prueba ADB primero (más rápido, module 2),
/// después MTP — el primero cuyo marcador coincida con `device.marker_id`
/// gana. Para un `device` registrado antes de que existiera el marcador
/// (`marker_id: None`), cae a comparar por `hw_id` (comportamiento previo)
/// y, si encuentra el dispositivo así, aprovecha para escribirle un
/// marcador nuevo y devolverlo — de ahí el segundo elemento del resultado:
/// `Some(marker_id)` cuando hay que persistirlo en `devices.marker_id`
/// porque no existía o se acaba de generar.
#[cfg(target_os = "linux")]
fn connect_matching(device: &Device) -> Result<(ActiveDevice, Option<String>), SyncError> {
    if let Ok(candidates) = crate::sync::adb::list_devices() {
        for candidate in candidates {
            let Ok(adb_device) = crate::sync::adb::open_at(candidate.vendor_id, candidate.product_id) else {
                continue;
            };
            let mut active = ActiveDevice::Adb(adb_device);
            if let Some(marker_id) = &device.marker_id {
                if read_marker(&mut active, &device.target_dir).as_deref() == Some(marker_id.as_str()) {
                    return Ok((active, None));
                }
                continue;
            }
            let ActiveDevice::Adb(adb_device) = &mut active else { unreachable!() };
            let matches_hw_id =
                crate::sync::adb::serial_number(adb_device).ok().as_deref() == Some(device.hw_id.as_str());
            if matches_hw_id {
                let fresh_marker = marker::generate_marker_id();
                let _ = write_marker(&mut active, &device.target_dir, &fresh_marker);
                return Ok((active, Some(fresh_marker)));
            }
        }
    }

    if let Ok(candidates) = crate::sync::mtp::list_devices() {
        for candidate in candidates {
            let Ok(mtp_device) = crate::sync::mtp::open_device_at(candidate.index) else {
                continue;
            };
            let mut active = ActiveDevice::Mtp(mtp_device);
            if let Some(marker_id) = &device.marker_id {
                if read_marker(&mut active, &device.target_dir).as_deref() == Some(marker_id.as_str()) {
                    return Ok((active, None));
                }
                continue;
            }
            let matches_hw_id = candidate.hw_id.as_deref() == Some(device.hw_id.as_str());
            if matches_hw_id {
                let fresh_marker = marker::generate_marker_id();
                let _ = write_marker(&mut active, &device.target_dir, &fresh_marker);
                return Ok((active, Some(fresh_marker)));
            }
        }
    }

    Err(SyncError::DeviceNotFound)
}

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

/// Dispositivo MTP visto por `libmtp` (module 2) — deliberadamente
/// independiente de `usb::UsbDeviceInfo` (`rusb`): son dos enumeraciones
/// distintas, no hay forma confiable de cruzarlas por índice si un
/// dispositivo es USB-visible pero no habla MTP.
#[derive(Clone, serde::Serialize)]
pub struct MtpDeviceSummary {
    pub index: usize,
    pub friendly_name: String,
    pub hw_id: Option<String>,
}

#[cfg(target_os = "linux")]
#[tauri::command]
pub async fn list_mtp_devices() -> Result<Vec<MtpDeviceSummary>, AppError> {
    tauri::async_runtime::spawn_blocking(|| {
        Ok(crate::sync::mtp::list_devices()?
            .into_iter()
            .map(|d| MtpDeviceSummary { index: d.index, friendly_name: d.friendly_name, hw_id: d.hw_id })
            .collect())
    })
    .await
    .map_err(|_| SyncError::Mtp("tarea de detección MTP cancelada".into()))?
}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
pub async fn list_mtp_devices() -> Result<Vec<MtpDeviceSummary>, AppError> {
    Ok(Vec::new())
}

/// Dispositivo ADB visto por `adb_client` (module 2) — análogo a
/// `MtpDeviceSummary`, vendor_id/product_id en vez de índice porque
/// `find_all_connected_adb_devices` no enumera por índice estable.
#[derive(Clone, serde::Serialize)]
pub struct AdbDeviceSummary {
    pub vendor_id: u16,
    pub product_id: u16,
    pub description: String,
}

#[cfg(target_os = "linux")]
#[tauri::command]
pub async fn list_adb_devices() -> Result<Vec<AdbDeviceSummary>, AppError> {
    tauri::async_runtime::spawn_blocking(|| {
        Ok(crate::sync::adb::list_devices()?
            .into_iter()
            .map(|d| AdbDeviceSummary { vendor_id: d.vendor_id, product_id: d.product_id, description: d.description })
            .collect())
    })
    .await
    .map_err(|_| SyncError::Adb("tarea de detección ADB cancelada".into()))?
}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
pub async fn list_adb_devices() -> Result<Vec<AdbDeviceSummary>, AppError> {
    Ok(Vec::new())
}

/// Crea (o actualiza, si ya existía por `hw_id`) el registro de
/// sincronización, sea por MTP (`index` de `list_mtp_devices`) o por ADB
/// (`vendor_id`/`product_id` de `list_adb_devices`) — el puente que
/// faltaba entre "detectado" y "dispositivo con el que se puede
/// sincronizar". Genera el marcador de identidad (module 2, "arbitraje de
/// transporte") y lo escribe en `target_dir` con el mismo transporte
/// elegido acá — a partir de ahí `sync_device` encuentra el dispositivo
/// sea cual sea el transporte que esté disponible en cada sync, sin
/// depender de a través de cuál se registró.
#[cfg(target_os = "linux")]
#[tauri::command]
pub async fn register_sync_device(
    state: State<'_, AppState>,
    transport: String,
    index: Option<usize>,
    vendor_id: Option<u16>,
    product_id: Option<u16>,
    alias: String,
    target_dir: String,
) -> Result<Device, AppError> {
    let marker_id = marker::generate_marker_id();
    let target_dir_for_task = target_dir.clone();
    let marker_id_for_task = marker_id.clone();

    type RegisterTaskResult = Result<(String, String, Option<u16>, Option<u16>), SyncError>;
    let (hw_id, sync_mode, adb_vendor_id, adb_product_id) =
        tauri::async_runtime::spawn_blocking(move || -> RegisterTaskResult {
            match transport.as_str() {
                "adb" => {
                    let vendor_id = vendor_id.ok_or(SyncError::DeviceNotFound)?;
                    let product_id = product_id.ok_or(SyncError::DeviceNotFound)?;
                    let mut device = crate::sync::adb::open_at(vendor_id, product_id)?;
                    let hw_id = crate::sync::adb::serial_number(&mut device)?;
                    let mut active = ActiveDevice::Adb(device);
                    write_marker(&mut active, &target_dir_for_task, &marker_id_for_task)?;
                    Ok((hw_id, "adb".to_string(), Some(vendor_id), Some(product_id)))
                }
                "mtp" => {
                    let index = index.ok_or(SyncError::DeviceNotFound)?;
                    let device = crate::sync::mtp::open_device_at(index)?;
                    let hw_id = crate::sync::mtp::serial_number(&device)?;
                    let mut active = ActiveDevice::Mtp(device);
                    write_marker(&mut active, &target_dir_for_task, &marker_id_for_task)?;
                    Ok((hw_id, "mtp".to_string(), None, None))
                }
                _ => Err(SyncError::NotImplemented("register_sync_device: transporte desconocido")),
            }
        })
        .await
        .map_err(|_| SyncError::Mtp("tarea de registro cancelada".into()))??;

    let device = Device {
        id: 0,
        hw_id,
        alias,
        sync_mode,
        target_dir,
        transcode_enabled: false,
        target_format: None,
        target_bitrate: None,
        marker_id: Some(marker_id),
        adb_vendor_id: adb_vendor_id.map(i32::from),
        adb_product_id: adb_product_id.map(i32::from),
    };
    let id = queries::upsert_device(&state.db(), &device)?;
    Ok(Device { id, ..device })
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct RemoteFileSummary {
    pub name: String,
    pub path: String,
}

#[derive(Clone, serde::Serialize)]
pub struct AdoptSummary {
    pub adopted: u32,
    pub orphans: Vec<RemoteFileSummary>,
}

#[derive(Clone, serde::Serialize)]
pub struct ScanProgress {
    pub folders_scanned: u32,
    pub files_found: u32,
}

fn orphans_cache_key(device_id: i64) -> String {
    format!("mtp_orphans_{device_id}")
}

/// "Adopta" música que ya estaba en el teléfono antes de usar Vitrola:
/// recorre `scan_path` recursivamente (`list_files_recursive` — un viaje de
/// red por carpeta, no por canción, así que escala a bibliotecas de miles
/// de temas) y cruza cada archivo encontrado contra la biblioteca local por
/// (nombre de archivo, tamaño en bytes) — MTP no expone un hash barato con
/// el que comparar sin descargar el archivo entero. Lo que coincide se
/// anota directo en `sync_ledger` con la ruta donde ya estaba (sin subir
/// nada ni tocar el teléfono); así el plan de sincronización deja de verlo
/// como pendiente y "Sincronizar" no lo duplica. Lo que NO coincide son
/// "huérfanos" (existen en el teléfono, no en la biblioteca) — se
/// devuelven y se cachean en `app_settings` para el dashboard, sin volver
/// a tocar el teléfono hasta el próximo escaneo explícito.
#[cfg(target_os = "linux")]
#[tauri::command]
pub async fn adopt_existing_files(
    app: AppHandle,
    state: State<'_, AppState>,
    device_id: i64,
    scan_path: Vec<String>,
) -> Result<AdoptSummary, AppError> {
    let device = queries::get_device(&state.db(), device_id)?.ok_or(SyncError::DeviceNotFound)?;
    let tracks = queries::list_tracks(&state.db())?;

    // Arbitraje de transporte (module 2): mismo `connect_matching` que usa
    // `sync_device`, así el escaneo funciona sea cual sea el transporte
    // disponible en este momento para este dispositivo. `ActiveDevice` no
    // es `Send` (apunta a un `*mut` de `libmtp`), así que se conecta, se
    // usa y se suelta enteramente dentro de este `spawn_blocking` — solo
    // los datos ya extraídos cruzan el `.await`.
    let device_for_task = device.clone();
    let (fresh_marker, remote_files) = tauri::async_runtime::spawn_blocking(move || -> Result<_, SyncError> {
        let (mut active, fresh_marker) = connect_matching(&device_for_task)?;
        let on_progress = |folders_scanned: usize, files_found: usize| {
            let _ = app.emit(
                "vitrola://adopt-progress",
                ScanProgress { folders_scanned: folders_scanned as u32, files_found: files_found as u32 },
            );
        };
        let remote_files: Vec<(String, u64, String)> = match &mut active {
            ActiveDevice::Mtp(mtp_device) => crate::sync::mtp::list_files_recursive(mtp_device, &scan_path, on_progress)?
                .into_iter()
                .map(|f| (f.name, f.size, f.path))
                .collect(),
            ActiveDevice::Adb(adb_device) => crate::sync::adb::list_files_recursive(adb_device, &scan_path, on_progress)?
                .into_iter()
                .map(|f| (f.name, f.size, f.path))
                .collect(),
        };
        Ok((fresh_marker, remote_files))
    })
    .await
    .map_err(|_| SyncError::Mtp("tarea de adopción cancelada".into()))??;

    if let Some(marker_id) = fresh_marker {
        queries::upsert_device(&state.db(), &Device { marker_id: Some(marker_id), ..device })?;
    }

    let mut by_key: std::collections::HashMap<(String, u64), &crate::db::models::Track> =
        std::collections::HashMap::new();
    for track in &tracks {
        let local_path = std::path::Path::new(&track.file_path);
        let Some(name) = local_path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Ok(metadata) = std::fs::metadata(local_path) else {
            continue;
        };
        by_key.entry((name.to_lowercase(), metadata.len())).or_insert(track);
    }

    let mut adopted = 0u32;
    let mut orphans = Vec::new();
    for (name, size, path) in remote_files {
        let key = (name.to_lowercase(), size);
        match by_key.get(&key) {
            Some(track) => {
                queries::record_sync(&state.db(), device_id, track.id, &track.file_hash, &path)?;
                adopted += 1;
            }
            None => orphans.push(RemoteFileSummary { name, path }),
        }
    }

    let cache_json = serde_json::to_string(&orphans).map_err(|e| SyncError::Mtp(e.to_string()))?;
    queries::set_setting(&state.db(), &orphans_cache_key(device_id), &cache_json)?;

    Ok(AdoptSummary { adopted, orphans })
}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
pub async fn adopt_existing_files(
    _app: AppHandle,
    _state: State<'_, AppState>,
    _device_id: i64,
    _scan_path: Vec<String>,
) -> Result<AdoptSummary, AppError> {
    Err(SyncError::NotImplemented("adopt_existing_files").into())
}

/// Últimos huérfanos conocidos para `device_id` (caché local en
/// `app_settings`, ver `adopt_existing_files`) — para hidratar el
/// dashboard sin volver a tocar el teléfono. `None` si nunca se escaneó.
#[tauri::command]
pub async fn get_cached_device_scan(
    state: State<'_, AppState>,
    device_id: i64,
) -> Result<Option<Vec<RemoteFileSummary>>, AppError> {
    let Some(raw) = queries::get_setting(&state.db(), &orphans_cache_key(device_id))? else {
        return Ok(None);
    };
    let orphans = serde_json::from_str(&raw).map_err(|e| SyncError::Mtp(e.to_string()))?;
    Ok(Some(orphans))
}

/// Subcarpetas directas de `path` (vacío = raíz) dentro del dispositivo en
/// la posición `index` — para que el usuario elija/explore dónde
/// sincronizar en vez de escribir la ruta a mano.
#[cfg(target_os = "linux")]
#[tauri::command]
pub async fn list_mtp_folders(index: usize, path: Vec<String>) -> Result<Vec<String>, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut device = crate::sync::mtp::open_device_at(index)?;
        Ok(crate::sync::mtp::list_folders(&mut device, &path)?)
    })
    .await
    .map_err(|_| SyncError::Mtp("tarea de exploración MTP cancelada".into()))?
}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
pub async fn list_mtp_folders(_index: usize, _path: Vec<String>) -> Result<Vec<String>, AppError> {
    Ok(Vec::new())
}

/// Crea `name` dentro de `path` (que debe existir) y devuelve la lista de
/// subcarpetas resultante, para refrescar el explorador sin un viaje aparte.
#[cfg(target_os = "linux")]
#[tauri::command]
pub async fn create_mtp_folder(index: usize, path: Vec<String>, name: String) -> Result<Vec<String>, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut device = crate::sync::mtp::open_device_at(index)?;
        Ok(crate::sync::mtp::create_folder_at(&mut device, &path, &name)?)
    })
    .await
    .map_err(|_| SyncError::Mtp("tarea de exploración MTP cancelada".into()))?
}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
pub async fn create_mtp_folder(_index: usize, _path: Vec<String>, _name: String) -> Result<Vec<String>, AppError> {
    Err(SyncError::NotImplemented("create_mtp_folder").into())
}

/// Subcarpetas directas de `path` (vacío = raíz del storage) del
/// dispositivo ADB `(vendor_id, product_id)` — análogo a `list_mtp_folders`.
#[cfg(target_os = "linux")]
#[tauri::command]
pub async fn list_adb_folders(vendor_id: u16, product_id: u16, path: Vec<String>) -> Result<Vec<String>, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut device = crate::sync::adb::open_at(vendor_id, product_id)?;
        Ok(crate::sync::adb::list_folders(&mut device, &path)?)
    })
    .await
    .map_err(|_| SyncError::Adb("tarea de exploración ADB cancelada".into()))?
}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
pub async fn list_adb_folders(_vendor_id: u16, _product_id: u16, _path: Vec<String>) -> Result<Vec<String>, AppError> {
    Ok(Vec::new())
}

/// Crea `name` dentro de `path` (vía `mkdir -p`) y devuelve la lista de
/// subcarpetas resultante — análogo a `create_mtp_folder`.
#[cfg(target_os = "linux")]
#[tauri::command]
pub async fn create_adb_folder(
    vendor_id: u16,
    product_id: u16,
    path: Vec<String>,
    name: String,
) -> Result<Vec<String>, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut device = crate::sync::adb::open_at(vendor_id, product_id)?;
        Ok(crate::sync::adb::create_folder_at(&mut device, &path, &name)?)
    })
    .await
    .map_err(|_| SyncError::Adb("tarea de exploración ADB cancelada".into()))?
}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
pub async fn create_adb_folder(
    _vendor_id: u16,
    _product_id: u16,
    _path: Vec<String>,
    _name: String,
) -> Result<Vec<String>, AppError> {
    Err(SyncError::NotImplemented("create_adb_folder").into())
}

/// Subcarpetas directas de `path` de un dispositivo **ya registrado**
/// (`device_id`), sea cual sea el transporte disponible en este momento —
/// a diferencia de `list_mtp_folders`/`list_adb_folders` (que exploran un
/// dispositivo recién detectado, todavía sin registrar, así que necesitan
/// su índice/vendor+product a mano), este usa el mismo `connect_matching`
/// que `sync_device`/`adopt_existing_files` para no depender de con qué
/// transporte se registró. Lo usa el explorador de "Escanear teléfono"
/// dentro del panel de un dispositivo ya registrado.
#[cfg(target_os = "linux")]
#[tauri::command]
pub async fn list_device_folders(
    state: State<'_, AppState>,
    device_id: i64,
    path: Vec<String>,
) -> Result<Vec<String>, AppError> {
    let device = queries::get_device(&state.db(), device_id)?.ok_or(SyncError::DeviceNotFound)?;
    tauri::async_runtime::spawn_blocking(move || {
        let (mut active, _fresh_marker) = connect_matching(&device)?;
        Ok(match &mut active {
            ActiveDevice::Mtp(mtp_device) => crate::sync::mtp::list_folders(mtp_device, &path)?,
            ActiveDevice::Adb(adb_device) => crate::sync::adb::list_folders(adb_device, &path)?,
        })
    })
    .await
    .map_err(|_| SyncError::Mtp("tarea de exploración cancelada".into()))?
}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
pub async fn list_device_folders(
    _state: State<'_, AppState>,
    _device_id: i64,
    _path: Vec<String>,
) -> Result<Vec<String>, AppError> {
    Ok(Vec::new())
}

/// Análogo a `list_device_folders` para crear una carpeta nueva.
#[cfg(target_os = "linux")]
#[tauri::command]
pub async fn create_device_folder(
    state: State<'_, AppState>,
    device_id: i64,
    path: Vec<String>,
    name: String,
) -> Result<Vec<String>, AppError> {
    let device = queries::get_device(&state.db(), device_id)?.ok_or(SyncError::DeviceNotFound)?;
    tauri::async_runtime::spawn_blocking(move || {
        let (mut active, _fresh_marker) = connect_matching(&device)?;
        Ok(match &mut active {
            ActiveDevice::Mtp(mtp_device) => crate::sync::mtp::create_folder_at(mtp_device, &path, &name)?,
            ActiveDevice::Adb(adb_device) => crate::sync::adb::create_folder_at(adb_device, &path, &name)?,
        })
    })
    .await
    .map_err(|_| SyncError::Mtp("tarea de exploración cancelada".into()))?
}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
pub async fn create_device_folder(
    _state: State<'_, AppState>,
    _device_id: i64,
    _path: Vec<String>,
    _name: String,
) -> Result<Vec<String>, AppError> {
    Err(SyncError::NotImplemented("create_device_folder").into())
}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
pub async fn register_sync_device(
    _state: State<'_, AppState>,
    _transport: String,
    _index: Option<usize>,
    _vendor_id: Option<u16>,
    _product_id: Option<u16>,
    _alias: String,
    _target_dir: String,
) -> Result<Device, AppError> {
    Err(SyncError::NotImplemented("register_sync_device").into())
}

/// Progreso de una sincronización en curso — mismo criterio que
/// `vitrola://import-progress` (module 8): copiar varias pistas a un
/// teléfono por USB puede tardar, y dejar la UI sin señales sería una mala
/// experiencia.
#[derive(Clone, serde::Serialize)]
pub struct SyncProgress {
    pub synced: u32,
    pub total: u32,
    pub current_file: String,
}

#[derive(Clone, serde::Serialize)]
pub struct SyncSummary {
    pub synced: u32,
    pub failed: u32,
}

/// Sincroniza `device_id` vía MTP: calcula el plan delta (`plan_device_sync`,
/// sin cambios), resuelve la ruta/hash de cada pista pendiente contra
/// `list_tracks` (mismo criterio que usa `sync::delta` internamente, sin
/// agregar una query de "track por id"), y sube cada una reusando la misma
/// conexión MTP abierta una sola vez. Una pista que falla no aborta el
/// resto del lote (`MTP debe recuperarse siempre`, normativa del proyecto)
/// — el resultado es un resumen de cuántas sincronizaron y cuántas no.
///
/// Fase A (async, aquí mismo): por el perfil de transcodificación del
/// dispositivo (module 3, "calidad solo descendente" —
/// `transcode::policy::resolve_target`), cada pista pendiente que haga
/// falta convertir pasa por ffmpeg *antes* de la fase de push — la
/// transcodificación es async (`tokio::process::Command`) y no puede
/// invocarse dentro del `spawn_blocking` de la fase B. El resultado es la
/// ruta local final a subir (original o la del caché de transcodificación)
/// junto con la extensión real a usar en la ruta del dispositivo.
/// Fase B (sin cambios de fondo): push por MTP bloqueante, con rutas ya
/// resueltas.
#[cfg(target_os = "linux")]
#[tauri::command]
pub async fn sync_device(app: AppHandle, state: State<'_, AppState>, device_id: i64) -> Result<(), AppError> {
    let device = queries::get_device(&state.db(), device_id)?.ok_or(SyncError::DeviceNotFound)?;
    let plan = plan_device_sync(&state.db(), device_id)?;
    let pending_ids: std::collections::HashSet<i64> = plan
        .into_iter()
        .filter(|entry| matches!(entry.action, crate::sync::SyncAction::NeedsSync))
        .map(|entry| entry.track_id)
        .collect();

    if pending_ids.is_empty() {
        return Ok(());
    }

    let tracks: Vec<_> = queries::list_tracks(&state.db())?
        .into_iter()
        .filter(|t| pending_ids.contains(&t.id))
        .collect();

    let (templates, delimiters, ffmpeg_binary) = {
        let config = state.config();
        (config.templates.clone(), config.delimiters.clone(), config.paths.path_binary_ffmpeg.clone())
    };

    let total = tracks.len() as u32;
    let app_for_task = app.clone();

    let mut resolved = Vec::with_capacity(tracks.len());
    for track in tracks {
        let push_path = match crate::transcode::policy::resolve_target(&device, &track.format) {
            Some((format, bitrate)) => {
                let dest = crate::transcode::transcode_track(
                    std::path::Path::new(&ffmpeg_binary),
                    std::path::Path::new(&track.file_path),
                    &track.file_hash,
                    &format,
                    bitrate,
                )
                .await?;
                (dest, format)
            }
            None => (std::path::PathBuf::from(&track.file_path), track.format.to_lowercase()),
        };
        resolved.push((track, push_path.0, push_path.1));
    }

    // El push en sí (bloqueante, USB) corre en spawn_blocking sin tocar
    // `state.db()` — mantener el mutex compartido tomado durante toda la
    // sincronización (potencialmente varios archivos, cada uno tardando
    // segundos por USB) dejaría a cualquier otro comando de la app
    // esperando ese lock todo ese tiempo. Los éxitos se registran en el
    // hilo async, después, con el lock tomado solo lo justo por pista.
    //
    // Arbitraje de transporte (module 2): `connect_matching` prueba ADB y
    // MTP y usa el primero cuyo marcador coincida con este dispositivo —
    // `ActiveDevice` no es `Send` (apunta a un `*mut` de `libmtp`), así que
    // se conecta, se usa para todo el lote y se suelta enteramente dentro
    // de este `spawn_blocking`.
    type SyncTaskResult = Result<(Vec<(i64, String, String, bool)>, Option<String>, &'static str), AppError>;

    let device_for_task = device.clone();
    let (results, fresh_marker, transport_used) = tauri::async_runtime::spawn_blocking(
        move || -> SyncTaskResult {
            let (mut active, fresh_marker) = connect_matching(&device_for_task)?;
            let transport_used = match &active {
                ActiveDevice::Mtp(_) => "mtp",
                ActiveDevice::Adb(_) => "adb",
            };
            let mut results = Vec::with_capacity(resolved.len());

            for (i, (track, local_path, extension)) in resolved.iter().enumerate() {
                let ctx = crate::path_router::template::TrackContext {
                    artists: track.artist_name.clone().into_iter().collect(),
                    album_artists: track.artist_name.clone().into_iter().collect(),
                    album_title: track.album_title.clone(),
                    track_title: track.title.clone(),
                    album_track_num: track.track_number.and_then(|n| u32::try_from(n).ok()),
                    ..Default::default()
                };
                let rendered = crate::path_router::template::render_album_path(&templates, &delimiters, &ctx);
                let device_file_path =
                    format!("{}/{}.{}", device_for_task.target_dir.trim_end_matches('/'), rendered, extension);

                let _ = app_for_task.emit(
                    "vitrola://sync-progress",
                    SyncProgress { synced: i as u32, total, current_file: track.title.clone() },
                );

                let push_result = match &mut active {
                    ActiveDevice::Mtp(mtp_device) => {
                        crate::sync::mtp::push_file_to_device(local_path, mtp_device, &device_file_path)
                    }
                    ActiveDevice::Adb(adb_device) => {
                        crate::sync::adb::push_file_to_device(local_path, adb_device, &device_file_path)
                    }
                };
                let ok = match push_result {
                    Ok(()) => true,
                    Err(err) => {
                        log::warn!("sync: falló '{}' ({device_file_path}): {err}", track.title);
                        false
                    }
                };
                results.push((track.id, track.file_hash.clone(), device_file_path, ok));
            }

            let _ = app_for_task.emit(
                "vitrola://sync-progress",
                SyncProgress { synced: total, total, current_file: String::new() },
            );
            Ok((results, fresh_marker, transport_used))
        },
    )
    .await
    .map_err(|_| SyncError::Mtp("tarea de sincronización cancelada".into()))??;

    let mut synced = 0u32;
    let mut failed = 0u32;
    for (track_id, file_hash, device_file_path, ok) in results {
        if ok {
            queries::record_sync(&state.db(), device_id, track_id, &file_hash, &device_file_path)?;
            synced += 1;
        } else {
            failed += 1;
        }
    }

    // `sync_mode` pasa a ser informativo ("último transporte usado", ver
    // module 2) en vez de una elección fija de registro.
    if fresh_marker.is_some() || device.sync_mode != transport_used {
        queries::upsert_device(
            &state.db(),
            &Device {
                sync_mode: transport_used.to_string(),
                marker_id: fresh_marker.or(device.marker_id.clone()),
                ..device
            },
        )?;
    }

    let _ = app.emit("vitrola://sync-summary", SyncSummary { synced, failed });
    Ok(())
}

/// Desregistra un dispositivo (la confirmación vive en el frontend, igual
/// que `delete_playlist`). No toca el teléfono para nada — solo borra la
/// fila de `devices`; `sync_ledger` se limpia solo por `ON DELETE CASCADE`.
#[tauri::command]
pub async fn unregister_sync_device(state: State<'_, AppState>, device_id: i64) -> Result<(), AppError> {
    Ok(queries::delete_device(&state.db(), device_id)?)
}

/// Actualiza el perfil de transcodificación de un dispositivo ya
/// registrado (`register_sync_device` lo deja siempre desactivado). No
/// toca MTP para nada — solo reescribe la fila en `devices` reusando
/// `upsert_device` (`ON CONFLICT(hw_id) DO UPDATE`) — así que a diferencia
/// de sus vecinos no necesita `#[cfg(target_os = "linux")]`.
#[tauri::command]
pub async fn update_device_transcode_profile(
    state: State<'_, AppState>,
    device_id: i64,
    transcode_enabled: bool,
    target_format: Option<String>,
    target_bitrate: Option<i32>,
) -> Result<Device, AppError> {
    let device = queries::get_device(&state.db(), device_id)?.ok_or(SyncError::DeviceNotFound)?;
    let updated = Device { transcode_enabled, target_format, target_bitrate, ..device };
    queries::upsert_device(&state.db(), &updated)?;
    Ok(updated)
}

/// Todavía no implementado: la transferencia real vía ADB requiere un
/// dispositivo Android conectado. Emite un evento de estado en vez de
/// bloquear la UI esperando algo que esta primera pasada no completa.
#[cfg(not(target_os = "linux"))]
#[tauri::command]
pub fn sync_device(app: AppHandle, _device_id: i64) -> Result<(), AppError> {
    let _ = app.emit("vitrola://status", StatusCode::SyncNotImplemented);
    Err(SyncError::NotImplemented("sync_device").into())
}
