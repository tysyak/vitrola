//! Motor de Sincronización / Sync Engine (module 2).
//!
//! `delta` es real: compara hashes contra `sync_ledger` sin tocar el
//! dispositivo. `adb`/`mtp` (transferencia real hacia/desde un dispositivo
//! Android conectado) son stubs en esta primera pasada del scaffold.

pub mod adb;
pub mod delta;
pub mod marker;
pub mod mtp;

pub use delta::{plan_device_sync, plan_track_sync, SyncAction, SyncPlanEntry};
