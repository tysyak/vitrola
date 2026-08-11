//! Gestión de Estado (module 4) + Migraciones (module 11): apertura de la
//! conexión SQLite en modo WAL, aplicación del esquema versionado, y la
//! capa de queries que el resto de módulos (Importer, Sync, comandos)
//! usan para leer/escribir `library`, `devices` y `sync_ledger`.

pub mod connection;
pub mod migrations;
pub mod models;
pub mod queries;

pub use connection::{open, open_in_memory};
