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

/// Vista de álbum para la grilla de la biblioteca: agrega el número de
/// pistas vía JOIN/COUNT, evitando que el frontend tenga que cruzar
/// `Album`+`Artist`+`Track` por su cuenta solo para pintar una tarjeta.
///
/// Agrupada por **título**, no por `albums.id`: un álbum compilatorio
/// (p. ej. la banda sonora de un ritmo-juego) suele tener una fila de
/// `albums` distinta por cada artista principal de sus pistas —
/// `get_or_create_album` las separa por `(title, artist_id)| — así que
/// agrupar por id mostraría el mismo álbum repetido una vez por artista.
/// Agrupar por título junta esas filas en una sola tarjeta con todos los
/// artistas listados en `artist_names`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlbumSummary {
    pub title: String,
    pub artist_names: Vec<String>,
    pub cover_art_path: Option<String>,
    pub track_count: i64,
}

/// Equivalente de [`AlbumSummary`] para artistas: cuenta álbumes/pistas
/// donde el artista participa (vía `track_artists`, no solo como álbum
/// principal) y toma la primera carátula disponible de sus álbumes como
/// carátula representativa para la tarjeta.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArtistSummary {
    pub id: i64,
    pub name: String,
    pub album_count: i64,
    pub track_count: i64,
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
