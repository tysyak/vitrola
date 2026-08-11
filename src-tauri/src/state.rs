use std::sync::{Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard};

use rusqlite::Connection;

use crate::audio::AudioPlayer;
use crate::error::TaggingError;
use crate::path_router::AppConfig;
use crate::tagging::{CoverArtArchiveClient, MusicBrainzClient};

/// Estado compartido de la app, inyectado a los comandos vía
/// `tauri::State`.
pub struct AppState {
    db: Mutex<Connection>,
    config: RwLock<AppConfig>,
    pub audio: AudioPlayer,
    pub musicbrainz: MusicBrainzClient,
    pub cover_art_archive: CoverArtArchiveClient,
}

impl AppState {
    pub fn new(db: Connection, config: AppConfig) -> Result<Self, TaggingError> {
        Ok(Self {
            db: Mutex::new(db),
            config: RwLock::new(config),
            audio: AudioPlayer::spawn(),
            musicbrainz: MusicBrainzClient::new()?,
            cover_art_archive: CoverArtArchiveClient::new()?,
        })
    }

    /// Un panic en otro comando mientras tenía el lock envenenaría el
    /// `Mutex`/`RwLock`; en vez de propagar ese panic a cada comando que
    /// solo quiere leer/escribir, se recupera el guard envenenado (los
    /// datos siguen siendo válidos, el panic no los corrompió).
    pub fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn config(&self) -> RwLockReadGuard<'_, AppConfig> {
        self.config
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn config_mut(&self) -> RwLockWriteGuard<'_, AppConfig> {
        self.config
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
