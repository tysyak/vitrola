use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Artist {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Genre {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Album {
    pub id: i64,
    pub title: String,
    pub artist_id: Option<i64>,
    pub release_year: Option<i32>,
    pub cover_art_path: Option<String>,
}

/// A diferencia de [`NewTrack`], esta forma incluye artista/álbum/carátula
/// ya resueltos vía JOIN — pensada para lectura (listar biblioteca,
/// mostrar en la UI, alimentar metadatos de MPRIS), no para insertar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: i64,
    pub file_path: String,
    pub file_hash: String,
    pub format: String,
    pub title: String,
    pub album_id: Option<i64>,
    pub genre_id: Option<i64>,
    pub track_number: Option<i32>,
    pub duration_seconds: Option<i32>,
    pub artist_name: Option<String>,
    pub album_title: Option<String>,
    pub cover_art_path: Option<String>,
}

/// Datos de una pista todavía sin `id`, tal como los produce el Library
/// Importer antes de insertarlos.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewTrack {
    pub file_path: String,
    pub file_hash: String,
    pub format: String,
    pub title: String,
    pub album_id: Option<i64>,
    pub genre_id: Option<i64>,
    pub track_number: Option<i32>,
    pub duration_seconds: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Device {
    pub id: i64,
    pub hw_id: String,
    pub alias: String,
    pub sync_mode: String,
    pub target_dir: String,
    pub transcode_enabled: bool,
    pub target_format: Option<String>,
    pub target_bitrate: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncLedgerEntry {
    pub device_id: i64,
    pub track_id: i64,
    pub host_file_hash: String,
    pub device_file_path: String,
}
