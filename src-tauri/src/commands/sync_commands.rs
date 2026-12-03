//! Comandos del Motor de Sincronización (module 2).
//!
//! Ningún comando de acá abre el dispositivo por su cuenta: todos pasan
//! por `state.device` (`sync::session`), que es el único dueño de la
//! conexión y la mantiene viva entre operaciones. El motivo está
//! documentado en el encabezado de `sync::session` — en resumen, abrir y
//! cerrar el teléfono en cada comando rompe el bus USB en hardware real.

use tauri::{AppHandle, Emitter};

use crate::db::models::Device;
use crate::db::queries;
use crate::error::{AppError, SyncError};
use crate::state::AppState;
use crate::sync::{marker, plan_device_sync, DeviceTarget, SyncItem, SyncPlanEntry};

use tauri::State;

#[tauri::command]
pub async fn list_sync_targets(state: State<'_, AppState>) -> Result<Vec<Device>, AppError> {
    Ok(queries::list_devices(&state.db())?)
}

/// Transferencia Delta (module 2): qué pistas ya están al día en el
/// dispositivo y cuáles necesitarían (re)sincronizarse. No requiere el
/// dispositivo conectado — compara hashes en la base de datos.
#[tauri::command]
pub async fn preview_sync_plan(state: State<'_, AppState>, device_id: i64) -> Result<Vec<SyncPlanEntry>, AppError> {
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
    pub vendor_id: u16,
    pub product_id: u16,
}

#[cfg(target_os = "linux")]
#[tauri::command]
pub async fn list_mtp_devices() -> Result<Vec<MtpDeviceSummary>, AppError> {
    tauri::async_runtime::spawn_blocking(|| {
        Ok(crate::sync::mtp::list_devices()?
            .into_iter()
            .map(|d| MtpDeviceSummary {
                index: d.index,
                friendly_name: d.friendly_name,
                hw_id: d.hw_id,
                vendor_id: d.vendor_id,
                product_id: d.product_id,
            })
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

/// Destino de un dispositivo todavía sin registrar, tal como lo nombra el
/// frontend al explorarlo o darlo de alta.
fn unregistered_target(
    transport: &str,
    index: Option<usize>,
    vendor_id: Option<u16>,
    product_id: Option<u16>,
) -> Result<DeviceTarget, SyncError> {
    match transport {
        "adb" => Ok(DeviceTarget::Adb {
            vendor_id: vendor_id.ok_or(SyncError::DeviceNotFound)?,
            product_id: product_id.ok_or(SyncError::DeviceNotFound)?,
        }),
        "mtp" => Ok(DeviceTarget::Mtp { index: index.ok_or(SyncError::DeviceNotFound)? }),
        _ => Err(SyncError::NotImplemented("transporte desconocido")),
    }
}

/// Busca, entre los dispositivos ya registrados, aquel cuyo marcador de
/// identidad está en el teléfono `target` (recién detectado, todavía
/// nombrado por su transporte). Es la única comparación confiable: el
/// mismo teléfono reporta un serial por MTP y otro distinto por ADB
/// (medido en el Armor 28 Ultra: `CBD9C2B2…` contra `5011AF10…`), así que
/// comparar `hw_id` lo hacía pasar por un dispositivo nuevo cada vez que
/// cambiaba el modo USB — y registrarlo otra vez sobrescribía el marcador
/// del registro original, dejándolo inalcanzable.
///
/// Si lo encuentra, le anota los ids USB con los que se lo vio, para que
/// la próxima vez el frontend lo reconozca sin tener que abrir el
/// dispositivo.
async fn find_registered_by_marker(
    state: &State<'_, AppState>,
    target: DeviceTarget,
    usb_ids: Option<(u16, u16)>,
) -> Result<Option<Device>, AppError> {
    let registered = queries::list_devices(&state.db())?;
    let mut target_dirs: Vec<String> = Vec::new();
    for device in registered.iter().filter(|d| d.marker_id.is_some()) {
        if !target_dirs.contains(&device.target_dir) {
            target_dirs.push(device.target_dir.clone());
        }
    }
    if target_dirs.is_empty() {
        return Ok(None);
    }

    let Some(found) = state.device.read_marker(target, target_dirs).await? else {
        return Ok(None);
    };
    let Some(device) = registered.into_iter().find(|d| d.marker_id.as_deref() == Some(found.as_str())) else {
        return Ok(None);
    };

    let device = match usb_ids {
        Some((vendor_id, product_id))
            if device.adb_vendor_id != Some(i32::from(vendor_id))
                || device.adb_product_id != Some(i32::from(product_id)) =>
        {
            let updated = Device {
                adb_vendor_id: Some(i32::from(vendor_id)),
                adb_product_id: Some(i32::from(product_id)),
                ..device
            };
            queries::upsert_device(&state.db(), &updated)?;
            updated
        }
        _ => device,
    };
    Ok(Some(device))
}

/// Si el dispositivo recién detectado (`transport` + ids) es en realidad
/// uno ya registrado, lo devuelve — lo usa la vista de Dispositivos para
/// no ofrecer registrar dos veces el mismo teléfono.
#[tauri::command]
pub async fn identify_detected_device(
    state: State<'_, AppState>,
    transport: String,
    index: Option<usize>,
    vendor_id: Option<u16>,
    product_id: Option<u16>,
) -> Result<Option<Device>, AppError> {
    let target = unregistered_target(&transport, index, vendor_id, product_id)?;
    find_registered_by_marker(&state, target, vendor_id.zip(product_id)).await
}

/// Crea el registro de sincronización, sea por MTP (`index` de
/// `list_mtp_devices`) o por ADB (`vendor_id`/`product_id` de
/// `list_adb_devices`) — el puente que faltaba entre "detectado" y
/// "dispositivo con el que se puede sincronizar". Genera el marcador de
/// identidad (module 2, "arbitraje de transporte") y lo escribe en
/// `target_dir` con el mismo transporte elegido acá — a partir de ahí
/// `sync_device` encuentra el dispositivo sea cual sea el transporte
/// disponible en cada sync, sin depender de a través de cuál se registró.
///
/// `vendor_id`/`product_id` se guardan también al registrar por MTP: son
/// los ids USB del teléfono, iguales para los dos transportes.
///
/// Antes de escribir nada comprueba si el teléfono ya lleva el marcador
/// de un dispositivo registrado: en ese caso devuelve ese registro tal
/// cual, en vez de crear un duplicado y pisarle el marcador al original.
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
    let target = unregistered_target(&transport, index, vendor_id, product_id)?;

    if let Some(existing) = find_registered_by_marker(&state, target.clone(), vendor_id.zip(product_id)).await? {
        log::info!("registro: el teléfono ya estaba registrado como '{}', no se duplica", existing.alias);
        return Ok(existing);
    }

    let marker_id = marker::generate_marker_id();
    let hw_id = state.device.adopt(target, target_dir.clone(), marker_id.clone()).await?;

    let device = Device {
        id: 0,
        hw_id,
        alias,
        sync_mode: transport,
        target_dir,
        transcode_enabled: false,
        target_format: None,
        target_bitrate: None,
        marker_id: Some(marker_id),
        adb_vendor_id: vendor_id.map(i32::from),
        adb_product_id: product_id.map(i32::from),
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
pub struct SyncSummary {
    pub synced: u32,
    pub failed: u32,
}

fn orphans_cache_key(device_id: i64) -> String {
    format!("mtp_orphans_{device_id}")
}

/// Persiste el marcador recién escrito por la sesión, si hubo uno (ver
/// `session::Outcome`). Se hace acá y no en el hilo de sesión porque ese
/// hilo no toca la base de datos.
fn persist_fresh_marker(state: &State<'_, AppState>, device: &Device, fresh: Option<String>) -> Result<(), AppError> {
    let Some(marker_id) = fresh else {
        return Ok(());
    };
    queries::upsert_device(&state.db(), &Device { marker_id: Some(marker_id), ..device.clone() })?;
    Ok(())
}

/// "Adopta" música que ya estaba en el teléfono antes de usar Vitrola:
/// recorre `scan_path` recursivamente (un viaje de red por carpeta, no por
/// canción, así que escala a bibliotecas de miles de temas) y cruza cada
/// archivo encontrado contra la biblioteca local por (nombre de archivo,
/// tamaño en bytes) — ningún transporte expone un hash barato con el que
/// comparar sin descargar el archivo entero. Lo que coincide se anota
/// directo en `sync_ledger` con la ruta donde ya estaba (sin subir nada ni
/// tocar el teléfono); así el plan de sincronización deja de verlo como
/// pendiente y "Sincronizar" no lo duplica. Lo que NO coincide son
/// "huérfanos" (existen en el teléfono, no en la biblioteca) — se
/// devuelven y se cachean en `app_settings` para el dashboard, sin volver
/// a tocar el teléfono hasta el próximo escaneo explícito.
#[tauri::command]
pub async fn adopt_existing_files(
    state: State<'_, AppState>,
    device_id: i64,
    scan_path: Vec<String>,
) -> Result<AdoptSummary, AppError> {
    let device = queries::get_device(&state.db(), device_id)?.ok_or(SyncError::DeviceNotFound)?;
    let tracks = queries::list_tracks(&state.db())?;

    let outcome = state.device.scan_files(DeviceTarget::registered(&device), scan_path).await?;
    persist_fresh_marker(&state, &device, outcome.fresh_marker)?;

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
    for file in outcome.value {
        let key = (file.name.to_lowercase(), file.size);
        match by_key.get(&key) {
            Some(track) => {
                queries::record_sync(&state.db(), device_id, track.id, &track.file_hash, &file.path)?;
                adopted += 1;
            }
            None => orphans.push(RemoteFileSummary { name: file.name, path: file.path }),
        }
    }

    let cache_json = serde_json::to_string(&orphans).map_err(|e| SyncError::Mtp(e.to_string()))?;
    queries::set_setting(&state.db(), &orphans_cache_key(device_id), &cache_json)?;

    Ok(AdoptSummary { adopted, orphans })
}

/// Últimos huérfanos conocidos para `device_id` (caché local en
/// `app_settings`, ver `adopt_existing_files`) — para hidratar el
/// dashboard sin volver a tocar el teléfono. `None` si nunca se escaneó.
#[tauri::command]
pub async fn get_cached_device_scan(
    state: State<'_, AppState>,
    device_id: i64,
) -> Result<Option<Vec<RemoteFileSummary>>, AppError> {
    let cached = queries::get_setting(&state.db(), &orphans_cache_key(device_id))?;
    let Some(raw) = cached else {
        return Ok(None);
    };
    let orphans = serde_json::from_str(&raw).map_err(|e| SyncError::Mtp(e.to_string()))?;
    Ok(Some(orphans))
}

/// Subcarpetas directas de `path` (vacío = raíz) del dispositivo MTP en la
/// posición `index` — para que el usuario elija/explore dónde sincronizar
/// en vez de escribir la ruta a mano.
#[tauri::command]
pub async fn list_mtp_folders(
    state: State<'_, AppState>,
    index: usize,
    path: Vec<String>,
) -> Result<Vec<String>, AppError> {
    Ok(state.device.list_folders(DeviceTarget::Mtp { index }, path).await?.value)
}

/// Crea `name` dentro de `path` (que debe existir) y devuelve la lista de
/// subcarpetas resultante, para refrescar el explorador sin un viaje aparte.
#[tauri::command]
pub async fn create_mtp_folder(
    state: State<'_, AppState>,
    index: usize,
    path: Vec<String>,
    name: String,
) -> Result<Vec<String>, AppError> {
    Ok(state.device.create_folder(DeviceTarget::Mtp { index }, path, name).await?.value)
}

/// Análogos a `list_mtp_folders`/`create_mtp_folder` para un dispositivo
/// ADB identificado por `(vendor_id, product_id)`.
#[tauri::command]
pub async fn list_adb_folders(
    state: State<'_, AppState>,
    vendor_id: u16,
    product_id: u16,
    path: Vec<String>,
) -> Result<Vec<String>, AppError> {
    Ok(state.device.list_folders(DeviceTarget::Adb { vendor_id, product_id }, path).await?.value)
}

#[tauri::command]
pub async fn create_adb_folder(
    state: State<'_, AppState>,
    vendor_id: u16,
    product_id: u16,
    path: Vec<String>,
    name: String,
) -> Result<Vec<String>, AppError> {
    Ok(state.device.create_folder(DeviceTarget::Adb { vendor_id, product_id }, path, name).await?.value)
}

/// Subcarpetas directas de `path` de un dispositivo **ya registrado**
/// (`device_id`), sea cual sea el transporte disponible en este momento —
/// a diferencia de `list_mtp_folders`/`list_adb_folders` (que exploran un
/// dispositivo recién detectado, todavía sin registrar, así que necesitan
/// su índice/vendor+product a mano). Lo usa el explorador de "Escanear
/// teléfono" dentro del panel de un dispositivo ya registrado.
#[tauri::command]
pub async fn list_device_folders(
    state: State<'_, AppState>,
    device_id: i64,
    path: Vec<String>,
) -> Result<Vec<String>, AppError> {
    let device = queries::get_device(&state.db(), device_id)?.ok_or(SyncError::DeviceNotFound)?;
    let outcome = state.device.list_folders(DeviceTarget::registered(&device), path).await?;
    persist_fresh_marker(&state, &device, outcome.fresh_marker)?;
    Ok(outcome.value)
}

/// Análogo a `list_device_folders` para crear una carpeta nueva.
#[tauri::command]
pub async fn create_device_folder(
    state: State<'_, AppState>,
    device_id: i64,
    path: Vec<String>,
    name: String,
) -> Result<Vec<String>, AppError> {
    let device = queries::get_device(&state.db(), device_id)?.ok_or(SyncError::DeviceNotFound)?;
    let outcome = state.device.create_folder(DeviceTarget::registered(&device), path, name).await?;
    persist_fresh_marker(&state, &device, outcome.fresh_marker)?;
    Ok(outcome.value)
}

/// Sincroniza `device_id`: calcula el plan delta (`plan_device_sync`),
/// resuelve la ruta/hash de cada pista pendiente contra `list_tracks`, y
/// sube cada una reusando la conexión persistente de `sync::session`. Una
/// pista que falla no aborta el resto del lote (normativa del proyecto: el
/// transporte debe recuperarse siempre) — el resultado es un resumen de
/// cuántas sincronizaron y cuántas no.
///
/// Fase A (async, acá): por el perfil de transcodificación del dispositivo
/// (module 3, "calidad solo descendente" — `transcode::policy::resolve_target`),
/// cada pista pendiente que haga falta convertir pasa por ffmpeg *antes*
/// de la fase de push, porque la transcodificación es async y el push vive
/// en el hilo de sesión. El resultado es la ruta local final a subir
/// (original o la del caché de transcodificación) junto con la extensión
/// real a usar en la ruta del dispositivo.
/// Fase B: el lote de push, en el hilo de sesión, con rutas ya resueltas.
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

    let mut items = Vec::with_capacity(tracks.len());
    for track in tracks {
        let (local_path, extension) = match crate::transcode::policy::resolve_target(&device, &track.format) {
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

        let ctx = crate::path_router::template::TrackContext {
            artists: track.artist_name.clone().into_iter().collect(),
            album_artists: track.artist_name.clone().into_iter().collect(),
            album_title: track.album_title.clone(),
            track_title: track.title.clone(),
            album_track_num: track.track_number.and_then(|n| u32::try_from(n).ok()),
            ..Default::default()
        };
        let rendered = crate::path_router::template::render_album_path(&templates, &delimiters, &ctx);
        let device_file_path = format!("{}/{}.{}", device.target_dir.trim_end_matches('/'), rendered, extension);

        items.push(SyncItem {
            track_id: track.id,
            file_hash: track.file_hash.clone(),
            title: track.title.clone(),
            local_path,
            device_file_path,
        });
    }

    let outcome = state.device.sync_batch(DeviceTarget::registered(&device), items).await?;

    let mut synced = 0u32;
    let mut failed = 0u32;
    for (track_id, file_hash, device_file_path, ok) in outcome.value.results {
        if ok {
            queries::record_sync(&state.db(), device_id, track_id, &file_hash, &device_file_path)?;
            synced += 1;
        } else {
            failed += 1;
        }
    }

    // `sync_mode` es informativo ("último transporte usado", ver module 2)
    // en vez de una elección fija de registro.
    let transport_used = outcome.value.transport;
    if outcome.fresh_marker.is_some() || device.sync_mode != transport_used {
        queries::upsert_device(
            &state.db(),
            &Device {
                sync_mode: transport_used.to_string(),
                marker_id: outcome.fresh_marker.or(device.marker_id.clone()),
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
/// Sí suelta la conexión: no tiene sentido seguir ocupando la interfaz USB
/// de un dispositivo que la app ya no va a usar.
#[tauri::command]
pub async fn unregister_sync_device(state: State<'_, AppState>, device_id: i64) -> Result<(), AppError> {
    queries::delete_device(&state.db(), device_id)?;
    let _ = state.device.release().await;
    Ok(())
}

/// Actualiza el perfil de transcodificación de un dispositivo ya
/// registrado (`register_sync_device` lo deja siempre desactivado). No
/// toca el teléfono para nada — solo reescribe la fila en `devices`
/// reusando `upsert_device` (`ON CONFLICT(hw_id) DO UPDATE`).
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unregistered_target_needs_the_ids_of_its_own_transport() {
        assert_eq!(
            unregistered_target("adb", None, Some(0x0e8d), Some(0x201d)).unwrap(),
            DeviceTarget::Adb { vendor_id: 0x0e8d, product_id: 0x201d }
        );
        assert_eq!(unregistered_target("mtp", Some(0), None, None).unwrap(), DeviceTarget::Mtp { index: 0 });

        // Faltando los ids del transporte elegido, no hay a qué apuntar.
        assert!(unregistered_target("adb", Some(0), None, None).is_err());
        assert!(unregistered_target("mtp", None, Some(1), Some(2)).is_err());
        assert!(unregistered_target("ftp", Some(0), None, None).is_err());
    }
}
