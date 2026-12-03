//! Motor de Sincronización / Sync Engine (module 2).
//!
//! `delta` compara hashes contra `sync_ledger` sin tocar el dispositivo.
//! `adb` y `mtp` son los dos transportes reales, y `session` es el dueño
//! de la conexión: ninguno de los dos se abre directamente desde los
//! comandos, porque el hardware real no tolera abrir y cerrar el
//! dispositivo en cada operación (ver el encabezado de `session`).

pub mod adb;
pub mod delta;
pub mod marker;
pub mod mtp;
pub mod session;

pub use delta::{plan_device_sync, plan_track_sync, SyncAction, SyncPlanEntry};
pub use session::{DeviceSession, DeviceTarget, KnownDevice, RemoteFile, ScanProgress, SyncItem, SyncProgress};
