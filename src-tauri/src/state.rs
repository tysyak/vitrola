use std::sync::{Mutex, MutexGuard};

use rusqlite::Connection;

/// Estado compartido de la app, inyectado a los comandos vía
/// `tauri::State`. Se amplía a medida que se agregan más módulos
/// (config de path router, handle de reproducción, etc.).
pub struct AppState {
    pub db: Mutex<Connection>,
}

impl AppState {
    pub fn new(db: Connection) -> Self {
        Self { db: Mutex::new(db) }
    }

    /// Un panic en otro comando mientras tenía el lock envenenaría el
    /// `Mutex`; en vez de propagar ese panic a cada comando que solo
    /// quiere leer/escribir un ajuste, se recupera el guard envenenado
    /// (los datos de SQLite siguen siendo válidos, el panic no los corrompió).
    pub fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
