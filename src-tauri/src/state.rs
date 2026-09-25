use std::sync::{Arc, Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard};

use rusqlite::Connection;
use tokio::sync::{Notify, Semaphore};

use crate::audio::AudioPlayer;
use crate::error::TaggingError;
use crate::mpd::MpdClient;
use crate::path_router::AppConfig;
use crate::sync::DeviceSession;
use crate::tagging::{CoverArtArchiveClient, MusicBrainzClient};

/// Estado compartido de la app, inyectado a los comandos vía
/// `tauri::State`.
pub struct AppState {
    db: Mutex<Connection>,
    config: RwLock<AppConfig>,
    pub audio: AudioPlayer,
    pub mpd: MpdClient,
    /// Dueño de la conexión con el teléfono (module 2). Vive en su propio
    /// hilo porque ni `MtpDevice` ni `ADBUSBDevice` son `Send`, y sobre
    /// todo porque la conexión tiene que ser **una sola y persistente**:
    /// abrir y cerrar el dispositivo en cada operación rompe el bus USB en
    /// hardware real (ver el encabezado de `sync::session`).
    pub device: DeviceSession,
    /// Cada carátula de MPD (ver `mpd::art`) abre su propia conexión TCP
    /// corta y aparte de la persistente de `idle`. Sin límite, una cola
    /// grande (miles de canciones reales) monta esa misma cantidad de
    /// `MpdArt` a la vez y dispara igual cantidad de conexiones
    /// simultáneas — la mayoría de los servidores MPD tienen un
    /// `max_connections` bajo (5-10 por defecto), así que sin este límite
    /// el propio servidor rechaza/cuelga casi todas y la UI se siente
    /// congelada. Un puñado de permisos alcanza: solo importan las
    /// carátulas visibles en un momento dado.
    pub mpd_art_semaphore: Arc<Semaphore>,
    pub musicbrainz: MusicBrainzClient,
    pub cover_art_archive: CoverArtArchiveClient,
    /// Señal para cancelar un análisis de YouTube en curso (module
    /// YouTube). Un solo slot alcanza: la UI solo permite un "Analizar" a
    /// la vez (el botón se deshabilita mientras hay uno en vuelo).
    youtube_probe_cancel: Mutex<Option<Arc<Notify>>>,
}

impl AppState {
    pub fn new(db: Connection, config: AppConfig, app_handle: tauri::AppHandle) -> Result<Self, TaggingError> {
        Ok(Self {
            db: Mutex::new(db),
            config: RwLock::new(config),
            audio: AudioPlayer::spawn(),
            device: DeviceSession::spawn(app_handle.clone()),
            mpd: MpdClient::spawn(app_handle),
            mpd_art_semaphore: Arc::new(Semaphore::new(3)),
            musicbrainz: MusicBrainzClient::new()?,
            cover_art_archive: CoverArtArchiveClient::new()?,
            youtube_probe_cancel: Mutex::new(None),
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

    /// Registra la señal de cancelación del análisis que está por arrancar,
    /// reemplazando cualquier señal anterior (no debería quedar ninguna
    /// viva, dado que la UI serializa los análisis, pero por las dudas no
    /// se acumulan).
    pub fn start_youtube_probe(&self) -> Arc<Notify> {
        let notify = Arc::new(Notify::new());
        *self
            .youtube_probe_cancel
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = Some(Arc::clone(&notify));
        notify
    }

    /// Se llama al terminar el análisis (éxito, error o cancelación) para
    /// que un `cancel_youtube_probe` tardío no le pegue a un análisis
    /// distinto que haya arrancado después.
    pub fn finish_youtube_probe(&self) {
        *self
            .youtube_probe_cancel
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = None;
    }

    /// Dispara la cancelación del análisis en curso, si hay uno. No hace
    /// nada si ya terminó — no es un error pedir cancelar algo que ya no
    /// está corriendo.
    pub fn cancel_youtube_probe(&self) {
        if let Some(notify) = self
            .youtube_probe_cancel
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take()
        {
            notify.notify_one();
        }
    }
}
