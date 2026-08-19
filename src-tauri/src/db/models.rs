use serde::{Deserialize, Serialize};

/// Distingue de qué tabla viene un [`Track`] aplanado: `tracks` (biblioteca
/// local, escaneada por el Importer) o `youtube_tracks` (module YouTube).
/// Ambas tablas son `AUTOINCREMENT` independientes, así que un id=5 local y
/// un id=5 de YouTube coexisten — sin este campo, la UI no podría distinguir
/// cuál de los dos está sonando.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrackOrigin {
    Local,
    Youtube,
}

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
    pub origin: TrackOrigin,
    /// `Some(video_id)` para pistas de YouTube, `None` para pistas locales.
    /// Los tags de un video se guardan por `video_id` (ver `video_tags`),
    /// no por `Track.id` — este campo es lo que permite al frontend editar
    /// esos tags sin que `Track` deje de ser agnóstico al origen.
    pub video_id: Option<String>,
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
    /// Id opaco (no un serial de transporte) escrito como archivo oculto en
    /// la raíz de `target_dir` (`sync::marker`) — permite reconocer el
    /// mismo dispositivo sin importar si se conecta por MTP o por ADB.
    pub marker_id: Option<String>,
    /// Solo para dispositivos registrados por ADB — `find_all_connected_adb_devices`
    /// no expone un serial estable como sí hace MTP, así que esto es lo que
    /// permite descartarlo de "detectados sin registrar" sin reconectar.
    pub adb_vendor_id: Option<i32>,
    pub adb_product_id: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncLedgerEntry {
    pub device_id: i64,
    pub track_id: i64,
    pub host_file_hash: String,
    pub device_file_path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DownloadMode {
    Audio,
    Video,
}

/// Fila cruda de `youtube_tracks` (module YouTube). Para mostrarla en la UI
/// se aplana a [`Track`] con [`TrackOrigin::Youtube`] — ver
/// `queries::list_youtube_tracks`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct YoutubeTrack {
    pub id: i64,
    pub video_id: String,
    pub title: String,
    pub uploader: Option<String>,
    pub duration_seconds: Option<i32>,
    pub thumbnail_path: Option<String>,
    pub mode: DownloadMode,
    pub quality: Option<String>,
    pub local_cache_path: String,
    pub source_url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tag {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    pub tags: Vec<String>,
}

/// Vista de playlist para el listado: agrega el conteo de pistas para no
/// obligar al frontend a pedir el detalle completo solo para mostrar una
/// tarjeta (mismo criterio que [`AlbumSummary`]/[`ArtistSummary`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaylistSummary {
    pub id: i64,
    pub name: String,
    pub tags: Vec<String>,
    pub item_count: i64,
}

/// Una fila de `playlist_items` ya resuelta a su [`Track`] real (local o de
/// YouTube). `item_id` es la identidad de la fila en la playlist, distinta
/// del id de la pista referenciada — necesaria para poder quitar/reordenar
/// un ítem puntual incluso si la misma pista apareciera dos veces.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaylistItemTrack {
    pub item_id: i64,
    pub track: Track,
}
