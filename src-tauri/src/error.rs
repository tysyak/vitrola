//! Códigos de error/estado constantes compartidos con el frontend.
//!
//! Normativa: Rust nunca emite strings localizados. Cada
//! variante de error expone un código SCREAMING_SNAKE_CASE estable
//! (`code()`); el frontend traduce ese código a través de `errorMap.ts` +
//! svelte-i18n. Los códigos de éxito/progreso (p. ej. `SYNC_OK`) no son
//! errores y por eso viajan como eventos Tauri via `StatusCode`, no como
//! parte de `Result`.

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

/// Código constante estable expuesto al frontend para un error o evento.
pub trait ErrorCode {
    fn code(&self) -> &'static str;
}

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("no se pudo abrir/operar la conexión SQLite: {0}")]
    Connection(#[from] rusqlite::Error),
    #[error("fallo al aplicar las migraciones del esquema: {0}")]
    Migration(#[from] rusqlite_migration::Error),
    #[error("no se pudo determinar el directorio de datos de la aplicación")]
    NoAppDataDir,
    #[error("error de E/S al respaldar la base de datos antes de migrar: {0}")]
    Io(#[from] std::io::Error),
}

impl ErrorCode for DbError {
    fn code(&self) -> &'static str {
        match self {
            DbError::Connection(_) => "ERR_DB_CONNECTION",
            DbError::Migration(_) => "ERR_DB_MIGRATION",
            DbError::NoAppDataDir => "ERR_DB_NO_APP_DATA_DIR",
            DbError::Io(_) => "ERR_DB_IO",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ImporterError {
    #[error("error de E/S durante el escaneo: {0}")]
    Io(#[from] std::io::Error),
    #[error("error de base de datos durante la importación: {0}")]
    Db(#[from] DbError),
    #[error("la ruta raíz de importación no existe o no es un directorio")]
    InvalidRoot,
}

impl ErrorCode for ImporterError {
    fn code(&self) -> &'static str {
        match self {
            ImporterError::Io(_) => "ERR_IMPORTER_IO",
            ImporterError::Db(_) => "ERR_IMPORTER_DB",
            ImporterError::InvalidRoot => "ERR_IMPORTER_INVALID_ROOT",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PathRouterError {
    #[error("error de E/S al leer/escribir config.toml: {0}")]
    Io(#[from] std::io::Error),
    #[error("config.toml inválido: {0}")]
    TomlDe(#[from] toml::de::Error),
    #[error("no se pudo serializar config.toml: {0}")]
    TomlSer(#[from] toml::ser::Error),
    #[error("plantilla de ruta inválida: {0}")]
    InvalidTemplate(String),
    #[error("no se pudo determinar el directorio de configuración de la aplicación")]
    NoConfigDir,
}

impl ErrorCode for PathRouterError {
    fn code(&self) -> &'static str {
        match self {
            PathRouterError::Io(_) => "ERR_PATH_ROUTER_IO",
            PathRouterError::TomlDe(_) => "ERR_PATH_ROUTER_TOML_DE",
            PathRouterError::TomlSer(_) => "ERR_PATH_ROUTER_TOML_SER",
            PathRouterError::InvalidTemplate(_) => "ERR_PATH_ROUTER_INVALID_TEMPLATE",
            PathRouterError::NoConfigDir => "ERR_PATH_ROUTER_NO_CONFIG_DIR",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum UsbError {
    #[error("error libusb: {0}")]
    Rusb(#[from] rusb::Error),
    #[error("permiso denegado al escribir la regla udev")]
    UdevPermissionDenied,
    #[error("funcionalidad no implementada todavía: {0}")]
    NotImplemented(&'static str),
}

impl ErrorCode for UsbError {
    fn code(&self) -> &'static str {
        match self {
            UsbError::Rusb(_) => "ERR_USB_RUSB",
            UsbError::UdevPermissionDenied => "ERR_UDEV_PERMISSION_DENIED",
            UsbError::NotImplemented(_) => "ERR_USB_NOT_IMPLEMENTED",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("error de base de datos durante la sincronización: {0}")]
    Db(#[from] DbError),
    #[error("el dispositivo está bloqueado")]
    DeviceLocked,
    #[error("el bus MTP está ocupado")]
    MtpBusy,
    #[error("el dispositivo no fue encontrado")]
    DeviceNotFound,
    #[error("el dispositivo no tiene espacio suficiente")]
    StorageFull,
    #[error("la ruta indicada no existe en el dispositivo")]
    RemotePathNotFound,
    #[error("hay un servidor adb del sistema ocupando el dispositivo")]
    AdbServerBusy,
    #[error("error de comunicación MTP: {0}")]
    Mtp(String),
    #[error("error de comunicación ADB: {0}")]
    Adb(String),
    #[error("funcionalidad no implementada todavía: {0}")]
    NotImplemented(&'static str),
}

impl ErrorCode for SyncError {
    fn code(&self) -> &'static str {
        match self {
            SyncError::Db(_) => "ERR_SYNC_DB",
            SyncError::DeviceLocked => "ERR_DEVICE_LOCKED",
            SyncError::MtpBusy => "ERR_MTP_BUSY",
            SyncError::DeviceNotFound => "ERR_DEVICE_NOT_FOUND",
            SyncError::StorageFull => "ERR_SYNC_STORAGE_FULL",
            SyncError::RemotePathNotFound => "ERR_SYNC_REMOTE_PATH_NOT_FOUND",
            SyncError::AdbServerBusy => "ERR_SYNC_ADB_SERVER_BUSY",
            SyncError::Mtp(_) => "ERR_SYNC_MTP_ERROR",
            SyncError::Adb(_) => "ERR_SYNC_ADB_ERROR",
            SyncError::NotImplemented(_) => "ERR_SYNC_NOT_IMPLEMENTED",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum TranscodeError {
    #[error("error de E/S durante la transcodificación: {0}")]
    Io(#[from] std::io::Error),
    #[error("ffmpeg terminó con error: {0}")]
    FfmpegFailed(String),
    #[error("no se encontró el binario de ffmpeg en la ruta configurada")]
    FfmpegNotFound,
}

impl ErrorCode for TranscodeError {
    fn code(&self) -> &'static str {
        match self {
            TranscodeError::Io(_) => "ERR_TRANSCODE_IO",
            TranscodeError::FfmpegFailed(_) => "ERR_TRANSCODE_FFMPEG_FAILED",
            TranscodeError::FfmpegNotFound => "ERR_TRANSCODE_FFMPEG_NOT_FOUND",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("no hay ningún dispositivo de salida de audio disponible")]
    NoOutputDevice,
    #[error("error del dispositivo de salida de audio: {0}")]
    OutputDevice(String),
    #[error("error al decodificar el archivo de audio: {0}")]
    Decode(String),
}

impl ErrorCode for AudioError {
    fn code(&self) -> &'static str {
        match self {
            AudioError::NoOutputDevice => "ERR_AUDIO_NO_OUTPUT_DEVICE",
            AudioError::OutputDevice(_) => "ERR_AUDIO_OUTPUT_DEVICE",
            AudioError::Decode(_) => "ERR_AUDIO_DECODE",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum YoutubeError {
    #[error("error de E/S al invocar yt-dlp: {0}")]
    Io(#[from] std::io::Error),
    #[error("no se encontró el binario de yt-dlp en la ruta configurada")]
    YtdlpNotFound,
    #[error("yt-dlp terminó con error: {0}")]
    YtdlpFailed(String),
    #[error("no se pudo interpretar la respuesta de yt-dlp: {0}")]
    Parse(String),
    #[error("URL de YouTube inválida o no soportada")]
    InvalidUrl,
    #[error("el video ya no está disponible en YouTube")]
    VideoUnavailable,
    #[error("yt-dlp tardó demasiado en responder")]
    Timeout,
    #[error("el usuario canceló la operación")]
    Cancelled,
    #[error("error de base de datos en el módulo de YouTube: {0}")]
    Db(#[from] DbError),
    #[error("error de red al descargar la miniatura: {0}")]
    Http(#[from] reqwest::Error),
}

impl ErrorCode for YoutubeError {
    fn code(&self) -> &'static str {
        match self {
            YoutubeError::Io(_) => "ERR_YOUTUBE_IO",
            YoutubeError::YtdlpNotFound => "ERR_YOUTUBE_YTDLP_NOT_FOUND",
            YoutubeError::YtdlpFailed(_) => "ERR_YOUTUBE_YTDLP_FAILED",
            YoutubeError::Parse(_) => "ERR_YOUTUBE_PARSE",
            YoutubeError::InvalidUrl => "ERR_YOUTUBE_INVALID_URL",
            YoutubeError::VideoUnavailable => "ERR_YOUTUBE_VIDEO_UNAVAILABLE",
            YoutubeError::Timeout => "ERR_YOUTUBE_TIMEOUT",
            YoutubeError::Cancelled => "ERR_YOUTUBE_CANCELLED",
            YoutubeError::Db(_) => "ERR_YOUTUBE_DB",
            YoutubeError::Http(_) => "ERR_YOUTUBE_HTTP",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PlaylistError {
    #[error("error de base de datos en el módulo de playlists: {0}")]
    Db(#[from] DbError),
    #[error("ya existe una lista de reproducción con ese nombre")]
    DuplicateName,
    #[error("la lista de reproducción no existe")]
    NotFound,
}

impl ErrorCode for PlaylistError {
    fn code(&self) -> &'static str {
        match self {
            PlaylistError::Db(_) => "ERR_PLAYLIST_DB",
            PlaylistError::DuplicateName => "ERR_PLAYLIST_DUPLICATE_NAME",
            PlaylistError::NotFound => "ERR_PLAYLIST_NOT_FOUND",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum TaggingError {
    #[error("error al leer/escribir tags: {0}")]
    Lofty(String),
    #[error("error de red al consultar MusicBrainz/Cover Art Archive: {0}")]
    Http(#[from] reqwest::Error),
    #[error("límite de tasa excedido")]
    RateLimited,
}

impl ErrorCode for TaggingError {
    fn code(&self) -> &'static str {
        match self {
            TaggingError::Lofty(_) => "ERR_TAGGING_LOFTY",
            TaggingError::Http(_) => "ERR_TAGGING_HTTP",
            TaggingError::RateLimited => "ERR_TAGGING_RATE_LIMITED",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum MpdError {
    #[error("error de E/S al hablar con el servidor MPD: {0}")]
    Io(#[from] std::io::Error),
    #[error("no se pudo conectar al servidor MPD (conexión rechazada)")]
    ConnectionRefused,
    #[error("no hay una conexión activa con MPD")]
    NotConnected,
    #[error("respuesta inesperada del servidor MPD: {0}")]
    Protocol(String),
    #[error("contraseña incorrecta para el servidor MPD")]
    AuthFailed,
    #[error("el servidor MPD tardó demasiado en responder")]
    Timeout,
}

impl ErrorCode for MpdError {
    fn code(&self) -> &'static str {
        match self {
            MpdError::Io(_) => "ERR_MPD_IO",
            MpdError::ConnectionRefused => "ERR_MPD_CONNECTION_REFUSED",
            MpdError::NotConnected => "ERR_MPD_NOT_CONNECTED",
            MpdError::Protocol(_) => "ERR_MPD_PROTOCOL",
            MpdError::AuthFailed => "ERR_MPD_AUTH_FAILED",
            MpdError::Timeout => "ERR_MPD_TIMEOUT",
        }
    }
}

/// Error unificado que cruza el IPC de Tauri como `Result<T, AppError>`.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error(transparent)]
    Db(#[from] DbError),
    #[error(transparent)]
    Importer(#[from] ImporterError),
    #[error(transparent)]
    PathRouter(#[from] PathRouterError),
    #[error(transparent)]
    Usb(#[from] UsbError),
    #[error(transparent)]
    Sync(#[from] SyncError),
    #[error(transparent)]
    Transcode(#[from] TranscodeError),
    #[error(transparent)]
    Audio(#[from] AudioError),
    #[error(transparent)]
    Tagging(#[from] TaggingError),
    #[error(transparent)]
    Youtube(#[from] YoutubeError),
    #[error(transparent)]
    Playlist(#[from] PlaylistError),
    #[error(transparent)]
    Mpd(#[from] MpdError),
}

impl ErrorCode for AppError {
    fn code(&self) -> &'static str {
        match self {
            AppError::Db(e) => e.code(),
            AppError::Importer(e) => e.code(),
            AppError::PathRouter(e) => e.code(),
            AppError::Usb(e) => e.code(),
            AppError::Sync(e) => e.code(),
            AppError::Transcode(e) => e.code(),
            AppError::Audio(e) => e.code(),
            AppError::Tagging(e) => e.code(),
            AppError::Youtube(e) => e.code(),
            AppError::Playlist(e) => e.code(),
            AppError::Mpd(e) => e.code(),
        }
    }
}

// thiserror variants envuelven tipos que no siempre implementan Serialize
// (p. ej. std::io::Error, rusqlite::Error), así que la serialización para
// el IPC de Tauri se escribe a mano en vez de derivarla.
impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("AppError", 2)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}

/// Señales de éxito/progreso emitidas como eventos Tauri (no son errores,
/// por lo que no pueden viajar dentro de un `Result::Err`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusCode {
    SyncOk,
    SyncNotImplemented,
    ImportStarted,
    ImportProgress,
    ImportComplete,
    TranscodeComplete,
    YoutubeDownloadStarted,
    YoutubeDownloadComplete,
}

impl StatusCode {
    pub const fn as_str(self) -> &'static str {
        match self {
            StatusCode::SyncOk => "SYNC_OK",
            StatusCode::SyncNotImplemented => "SYNC_NOT_IMPLEMENTED",
            StatusCode::ImportStarted => "IMPORT_STARTED",
            StatusCode::ImportProgress => "IMPORT_PROGRESS",
            StatusCode::ImportComplete => "IMPORT_COMPLETE",
            StatusCode::TranscodeComplete => "TRANSCODE_COMPLETE",
            StatusCode::YoutubeDownloadStarted => "YOUTUBE_DOWNLOAD_STARTED",
            StatusCode::YoutubeDownloadComplete => "YOUTUBE_DOWNLOAD_COMPLETE",
        }
    }
}

impl Serialize for StatusCode {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_match_spec_examples() {
        assert_eq!(AppError::from(SyncError::MtpBusy).code(), "ERR_MTP_BUSY");
        assert_eq!(
            AppError::from(UsbError::UdevPermissionDenied).code(),
            "ERR_UDEV_PERMISSION_DENIED"
        );
        assert_eq!(
            AppError::from(YoutubeError::VideoUnavailable).code(),
            "ERR_YOUTUBE_VIDEO_UNAVAILABLE"
        );
        assert_eq!(AppError::from(YoutubeError::Timeout).code(), "ERR_YOUTUBE_TIMEOUT");
        assert_eq!(AppError::from(MpdError::AuthFailed).code(), "ERR_MPD_AUTH_FAILED");
    }

    #[test]
    fn app_error_serializes_as_code_and_message() {
        let err = AppError::from(SyncError::DeviceLocked);
        let json = serde_json::to_value(&err).unwrap();
        assert_eq!(json["code"], "ERR_DEVICE_LOCKED");
        assert_eq!(json["message"], "el dispositivo está bloqueado");
    }

    #[test]
    fn status_code_serializes_as_plain_string() {
        let json = serde_json::to_value(StatusCode::SyncOk).unwrap();
        assert_eq!(json, "SYNC_OK");
    }

    #[test]
    fn every_status_code_is_screaming_snake_case() {
        let all = [
            StatusCode::SyncOk,
            StatusCode::SyncNotImplemented,
            StatusCode::ImportStarted,
            StatusCode::ImportProgress,
            StatusCode::ImportComplete,
            StatusCode::TranscodeComplete,
            StatusCode::YoutubeDownloadStarted,
            StatusCode::YoutubeDownloadComplete,
        ];
        for status in all {
            let s = status.as_str();
            assert!(s.chars().all(|c| c.is_ascii_uppercase() || c == '_'));
        }
    }
}
