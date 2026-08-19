use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::db::queries;
use crate::error::SyncError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SyncAction {
    /// El hash sincronizado coincide con el hash actual del archivo host.
    UpToDate,
    /// Nunca se sincronizó, o el hash host cambió desde la última vez
    /// (p. ej. se editaron los metadatos): hace falta (re)transferir.
    NeedsSync,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncPlanEntry {
    pub track_id: i64,
    pub action: SyncAction,
    /// Solo para mostrar en la UI (`preview_sync_plan`) — con miles de
    /// pistas, una lista de puros ids no dice nada útil.
    pub title: String,
    pub artist_name: Option<String>,
}

/// Transferencia Delta (module 2): compara el hash actual del archivo host
/// contra el último hash registrado en `sync_ledger` para ese
/// (device, track). No requiere el dispositivo conectado — es pura lectura
/// de la base de datos — por eso es real en esta pasada aunque el resto de
/// `sync` (adb/mtp) siga siendo stub.
pub fn plan_track_sync(
    conn: &Connection,
    device_id: i64,
    track_id: i64,
    current_host_hash: &str,
) -> Result<SyncAction, SyncError> {
    let synced_hash = queries::get_synced_hash(conn, device_id, track_id)?;
    Ok(match synced_hash {
        Some(hash) if hash == current_host_hash => SyncAction::UpToDate,
        _ => SyncAction::NeedsSync,
    })
}

/// Plan de sincronización completo para un dispositivo: qué pistas de la
/// biblioteca ya están al día y cuáles necesitan (re)transferirse.
pub fn plan_device_sync(
    conn: &Connection,
    device_id: i64,
) -> Result<Vec<SyncPlanEntry>, SyncError> {
    queries::list_tracks(conn)?
        .into_iter()
        .map(|track| {
            let action = plan_track_sync(conn, device_id, track.id, &track.file_hash)?;
            Ok(SyncPlanEntry {
                track_id: track.id,
                action,
                title: track.title,
                artist_name: track.artist_name,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connection::open_in_memory;
    use crate::db::models::{Device, NewTrack};

    fn make_device(conn: &Connection) -> i64 {
        queries::upsert_device(
            conn,
            &Device {
                id: 0,
                hw_id: "USB-DELTA".into(),
                alias: "Test".into(),
                sync_mode: "mtp".into(),
                target_dir: "/Music".into(),
                transcode_enabled: false,
                target_format: None,
                target_bitrate: None,
                marker_id: None,
                adb_vendor_id: None,
                adb_product_id: None,
            },
        )
        .unwrap()
    }

    fn make_track(conn: &Connection, path: &str, hash: &str) -> i64 {
        queries::upsert_track(
            conn,
            &NewTrack {
                file_path: path.into(),
                file_hash: hash.into(),
                format: "flac".into(),
                title: "T".into(),
                album_id: None,
                genre_id: None,
                track_number: None,
                duration_seconds: None,
            },
        )
        .unwrap()
    }

    #[test]
    fn a_track_never_synced_needs_sync() {
        let conn = open_in_memory().unwrap();
        let device_id = make_device(&conn);
        let track_id = make_track(&conn, "/a.flac", "hash-v1");

        assert_eq!(
            plan_track_sync(&conn, device_id, track_id, "hash-v1").unwrap(),
            SyncAction::NeedsSync
        );
    }

    #[test]
    fn a_track_synced_with_the_same_hash_is_up_to_date() {
        let conn = open_in_memory().unwrap();
        let device_id = make_device(&conn);
        let track_id = make_track(&conn, "/a.flac", "hash-v1");
        queries::record_sync(&conn, device_id, track_id, "hash-v1", "/sdcard/a.flac").unwrap();

        assert_eq!(
            plan_track_sync(&conn, device_id, track_id, "hash-v1").unwrap(),
            SyncAction::UpToDate
        );
    }

    #[test]
    fn a_changed_host_hash_needs_resync_even_if_previously_synced() {
        let conn = open_in_memory().unwrap();
        let device_id = make_device(&conn);
        let track_id = make_track(&conn, "/a.flac", "hash-v1");
        queries::record_sync(&conn, device_id, track_id, "hash-v1", "/sdcard/a.flac").unwrap();

        // El archivo host cambió (p. ej. se reescribieron los tags) y ahora
        // tiene un hash distinto al que quedó registrado en el ledger.
        assert_eq!(
            plan_track_sync(&conn, device_id, track_id, "hash-v2").unwrap(),
            SyncAction::NeedsSync
        );
    }

    #[test]
    fn plan_device_sync_aggregates_all_tracks() {
        let conn = open_in_memory().unwrap();
        let device_id = make_device(&conn);
        let synced = make_track(&conn, "/synced.flac", "hash-synced");
        let pending = make_track(&conn, "/pending.flac", "hash-pending");
        queries::record_sync(&conn, device_id, synced, "hash-synced", "/sdcard/synced.flac")
            .unwrap();

        let plan = plan_device_sync(&conn, device_id).unwrap();
        assert_eq!(plan.len(), 2);
        assert!(plan
            .iter()
            .any(|e| e.track_id == synced && e.action == SyncAction::UpToDate));
        assert!(plan
            .iter()
            .any(|e| e.track_id == pending && e.action == SyncAction::NeedsSync));
    }
}
