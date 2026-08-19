use rusqlite::{params, Connection, OptionalExtension};

use crate::error::{DbError, PlaylistError};

use super::models::{
    Album, AlbumSummary, Artist, ArtistSummary, Device, DownloadMode, NewTrack, Playlist,
    PlaylistItemTrack, PlaylistSummary, Track, TrackOrigin,
};

// ---------------------------------------------------------------------
// app_settings
// ---------------------------------------------------------------------

pub fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>, DbError> {
    conn.query_row(
        "SELECT value FROM app_settings WHERE key = ?1",
        params![key],
        |row| row.get(0),
    )
    .optional()
    .map_err(DbError::from)
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<(), DbError> {
    conn.execute(
        "INSERT INTO app_settings (key, value, updated_at) VALUES (?1, ?2, CURRENT_TIMESTAMP)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = CURRENT_TIMESTAMP",
        params![key, value],
    )?;
    Ok(())
}

/// Borra una preferencia guardada, para volver a su comportamiento por
/// defecto (p. ej. "dispositivo de salida" vuelve al default del sistema
/// en vez de quedar fijado a un id vacío). No es un error si la clave no
/// existía.
pub fn delete_setting(conn: &Connection, key: &str) -> Result<(), DbError> {
    conn.execute("DELETE FROM app_settings WHERE key = ?1", params![key])?;
    Ok(())
}

// ---------------------------------------------------------------------
// artists / genres
// ---------------------------------------------------------------------

pub fn get_or_create_artist(conn: &Connection, name: &str) -> Result<i64, DbError> {
    conn.execute(
        "INSERT INTO artists (name) VALUES (?1) ON CONFLICT(name) DO NOTHING",
        params![name],
    )?;
    let id = conn.query_row(
        "SELECT id FROM artists WHERE name = ?1",
        params![name],
        |row| row.get(0),
    )?;
    Ok(id)
}

pub fn get_or_create_genre(conn: &Connection, name: &str) -> Result<i64, DbError> {
    conn.execute(
        "INSERT INTO genres (name) VALUES (?1) ON CONFLICT(name) DO NOTHING",
        params![name],
    )?;
    let id = conn.query_row(
        "SELECT id FROM genres WHERE name = ?1",
        params![name],
        |row| row.get(0),
    )?;
    Ok(id)
}

pub fn list_artists(conn: &Connection) -> Result<Vec<Artist>, DbError> {
    let mut stmt = conn.prepare("SELECT id, name FROM artists ORDER BY name")?;
    let rows = stmt.query_map([], |row| {
        Ok(Artist {
            id: row.get(0)?,
            name: row.get(1)?,
        })
    })?;
    rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
}

// ---------------------------------------------------------------------
// albums
// ---------------------------------------------------------------------

/// `albums` no tiene una restricción UNIQUE sobre (title, artist_id) en el
/// esquema, así que "get or create" se hace con SELECT y luego INSERT si no
/// existe, en vez de un `ON CONFLICT`. `IS` (no `=`) para comparar
/// `artist_id`, que puede ser NULL.
pub fn get_or_create_album(
    conn: &Connection,
    title: &str,
    artist_id: Option<i64>,
) -> Result<i64, DbError> {
    let existing: Option<i64> = conn
        .query_row(
            "SELECT id FROM albums WHERE title = ?1 AND artist_id IS ?2",
            params![title, artist_id],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(id) = existing {
        return Ok(id);
    }
    conn.execute(
        "INSERT INTO albums (title, artist_id) VALUES (?1, ?2)",
        params![title, artist_id],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Fija `cover_art_path` solo si el álbum todavía no tenía una portada
/// registrada, para no pisar una carátula ya elegida manualmente por el
/// usuario en una reimportación posterior.
pub fn set_album_cover_if_missing(
    conn: &Connection,
    album_id: i64,
    cover_path: &str,
) -> Result<(), DbError> {
    conn.execute(
        "UPDATE albums SET cover_art_path = ?2 WHERE id = ?1 AND cover_art_path IS NULL",
        params![album_id, cover_path],
    )?;
    Ok(())
}

pub fn list_albums(conn: &Connection) -> Result<Vec<Album>, DbError> {
    let mut stmt =
        conn.prepare("SELECT id, title, artist_id, release_year, cover_art_path FROM albums")?;
    let rows = stmt.query_map([], |row| {
        Ok(Album {
            id: row.get(0)?,
            title: row.get(1)?,
            artist_id: row.get(2)?,
            release_year: row.get(3)?,
            cover_art_path: row.get(4)?,
        })
    })?;
    rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
}

/// Vista enriquecida para la grilla de álbumes (module frontend): lista de
/// artistas y conteo de pistas ya resueltos, para no obligar al frontend a
/// cruzar tres listas por su cuenta.
///
/// Agrupa por `al.title`, no por `al.id`: `get_or_create_album` separa
/// filas por `(title, artist_id)`, así que un álbum compilatorio con N
/// artistas principales entre sus pistas tiene N filas en `albums` con el
/// mismo título — agrupar por id mostraría esa tarjeta repetida N veces
/// (ver doc de [`AlbumSummary`]). La subconsulta de `artist_names` junta
/// los nombres de todas esas filas, ordenados y sin duplicados.
pub fn list_albums_with_details(conn: &Connection) -> Result<Vec<AlbumSummary>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT al.title,
            (SELECT GROUP_CONCAT(name, ', ') FROM (
                SELECT DISTINCT ar2.name AS name
                FROM albums al2
                JOIN artists ar2 ON ar2.id = al2.artist_id
                WHERE al2.title = al.title
                ORDER BY ar2.name
            )) AS artist_names,
            MAX(al.cover_art_path) AS cover_art_path,
            COUNT(t.id) AS track_count
         FROM albums al
         LEFT JOIN tracks t ON t.album_id = al.id
         GROUP BY al.title
         ORDER BY al.title",
    )?;
    let rows = stmt.query_map([], |row| {
        let artist_names: Option<String> = row.get(1)?;
        Ok(AlbumSummary {
            title: row.get(0)?,
            artist_names: artist_names
                .map(|names| names.split(", ").map(str::to_string).collect())
                .unwrap_or_default(),
            cover_art_path: row.get(2)?,
            track_count: row.get(3)?,
        })
    })?;
    rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
}

/// Vista enriquecida para la grilla de artistas: cuenta álbumes principales
/// y pistas donde el artista participa (vía `track_artists`, así que
/// featurings también cuentan), y toma prestada la primera carátula
/// disponible entre sus álbumes como carátula representativa.
pub fn list_artists_with_details(conn: &Connection) -> Result<Vec<ArtistSummary>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT
            ar.id, ar.name,
            (SELECT COUNT(*) FROM albums al WHERE al.artist_id = ar.id) AS album_count,
            (SELECT COUNT(*) FROM track_artists ta WHERE ta.artist_id = ar.id) AS track_count,
            (SELECT al2.cover_art_path FROM albums al2
             WHERE al2.artist_id = ar.id AND al2.cover_art_path IS NOT NULL
             LIMIT 1) AS cover_art_path
         FROM artists ar
         ORDER BY ar.name",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(ArtistSummary {
            id: row.get(0)?,
            name: row.get(1)?,
            album_count: row.get(2)?,
            track_count: row.get(3)?,
            cover_art_path: row.get(4)?,
        })
    })?;
    rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
}

// ---------------------------------------------------------------------
// tracks
// ---------------------------------------------------------------------

/// Inserta la pista o, si `file_path` ya existía, actualiza sus metadatos
/// (esto es lo que permite reimportar una biblioteca sin duplicar filas).
pub fn upsert_track(conn: &Connection, t: &NewTrack) -> Result<i64, DbError> {
    conn.execute(
        "INSERT INTO tracks (file_path, file_hash, format, title, album_id, genre_id, track_number, duration_seconds)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(file_path) DO UPDATE SET
            file_hash = excluded.file_hash,
            format = excluded.format,
            title = excluded.title,
            album_id = excluded.album_id,
            genre_id = excluded.genre_id,
            track_number = excluded.track_number,
            duration_seconds = excluded.duration_seconds,
            last_modified = CURRENT_TIMESTAMP",
        params![
            t.file_path,
            t.file_hash,
            t.format,
            t.title,
            t.album_id,
            t.genre_id,
            t.track_number,
            t.duration_seconds,
        ],
    )?;
    let id = conn.query_row(
        "SELECT id FROM tracks WHERE file_path = ?1",
        params![t.file_path],
        |row| row.get(0),
    )?;
    Ok(id)
}

pub fn link_track_artist(
    conn: &Connection,
    track_id: i64,
    artist_id: i64,
    is_primary: bool,
) -> Result<(), DbError> {
    conn.execute(
        "INSERT INTO track_artists (track_id, artist_id, is_primary) VALUES (?1, ?2, ?3)
         ON CONFLICT(track_id, artist_id) DO UPDATE SET is_primary = excluded.is_primary",
        params![track_id, artist_id, is_primary],
    )?;
    Ok(())
}

/// JOIN compartido por [`get_track_by_path`] y [`list_tracks`]: resuelve
/// artista principal/álbum/carátula para no dejar que cada consumidor
/// (UI, metadatos de MPRIS) tenga que hacer sus propias sub-consultas.
const TRACK_SELECT_WITH_METADATA: &str = "
    SELECT
        t.id, t.file_path, t.file_hash, t.format, t.title,
        t.album_id, t.genre_id, t.track_number, t.duration_seconds,
        (SELECT a.name FROM artists a
         JOIN track_artists ta ON ta.artist_id = a.id
         WHERE ta.track_id = t.id AND ta.is_primary = 1
         LIMIT 1) AS artist_name,
        al.title AS album_title,
        al.cover_art_path AS cover_art_path
    FROM tracks t
    LEFT JOIN albums al ON al.id = t.album_id
";

pub fn get_track_by_path(conn: &Connection, file_path: &str) -> Result<Option<Track>, DbError> {
    conn.query_row(
        &format!("{TRACK_SELECT_WITH_METADATA} WHERE t.file_path = ?1"),
        params![file_path],
        row_to_track,
    )
    .optional()
    .map_err(DbError::from)
}

pub fn list_tracks(conn: &Connection) -> Result<Vec<Track>, DbError> {
    let mut stmt = conn.prepare(&format!("{TRACK_SELECT_WITH_METADATA} ORDER BY t.title"))?;
    let rows = stmt.query_map([], row_to_track)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
}

/// Pistas de un álbum, en orden de pista — para la vista de detalle que se
/// abre al hacer clic en una tarjeta de la grilla de álbumes.
///
/// Recibe el **título**, no un `album_id`: la tarjeta de la grilla
/// representa potencialmente varias filas de `albums` con ese título (ver
/// [`list_albums_with_details`]), así que el detalle debe traer las
/// pistas de todas ellas, no solo de una.
pub fn list_tracks_by_album(conn: &Connection, title: &str) -> Result<Vec<Track>, DbError> {
    let mut stmt = conn.prepare(&format!(
        "{TRACK_SELECT_WITH_METADATA}
         WHERE t.album_id IN (SELECT id FROM albums WHERE title = ?1)
         ORDER BY t.track_number, t.title"
    ))?;
    let rows = stmt.query_map(params![title], row_to_track)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
}

/// Pistas donde `artist_id` participa (principal o featuring), para la
/// vista de detalle de artista.
pub fn list_tracks_by_artist(conn: &Connection, artist_id: i64) -> Result<Vec<Track>, DbError> {
    let mut stmt = conn.prepare(&format!(
        "{TRACK_SELECT_WITH_METADATA}
         WHERE t.id IN (SELECT track_id FROM track_artists WHERE artist_id = ?1)
         ORDER BY t.title"
    ))?;
    let rows = stmt.query_map(params![artist_id], row_to_track)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
}

fn row_to_track(row: &rusqlite::Row) -> rusqlite::Result<Track> {
    Ok(Track {
        id: row.get(0)?,
        file_path: row.get(1)?,
        file_hash: row.get(2)?,
        format: row.get(3)?,
        title: row.get(4)?,
        album_id: row.get(5)?,
        genre_id: row.get(6)?,
        track_number: row.get(7)?,
        duration_seconds: row.get(8)?,
        artist_name: row.get(9)?,
        album_title: row.get(10)?,
        cover_art_path: row.get(11)?,
        origin: TrackOrigin::Local,
        video_id: None,
    })
}

// ---------------------------------------------------------------------
// youtube_tracks (module YouTube)
// ---------------------------------------------------------------------

/// Datos de una pista de YouTube ya descargada, tal como los produce
/// `youtube::download::download_track` antes de insertarla.
pub struct NewYoutubeTrack<'a> {
    pub video_id: &'a str,
    pub title: &'a str,
    pub uploader: Option<&'a str>,
    pub duration_seconds: Option<i32>,
    pub thumbnail_path: Option<&'a str>,
    pub mode: DownloadMode,
    pub quality: &'a str,
    pub local_cache_path: &'a str,
    pub source_url: &'a str,
}

fn download_mode_str(mode: DownloadMode) -> &'static str {
    match mode {
        DownloadMode::Audio => "audio",
        DownloadMode::Video => "video",
    }
}

/// Inserta la pista o, si ya existía la misma (video_id, mode, quality),
/// actualiza sus metadatos — mismo criterio de idempotencia que
/// [`upsert_track`], para no duplicar filas al re-descargar un video ya
/// cacheado con el mismo modo/calidad.
pub fn insert_youtube_track(conn: &Connection, t: &NewYoutubeTrack) -> Result<i64, DbError> {
    let mode = download_mode_str(t.mode);
    conn.execute(
        "INSERT INTO youtube_tracks
            (video_id, title, uploader, duration_seconds, thumbnail_path, mode, quality, local_cache_path, source_url)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT(video_id, mode, quality) DO UPDATE SET
            title = excluded.title,
            uploader = excluded.uploader,
            duration_seconds = excluded.duration_seconds,
            thumbnail_path = excluded.thumbnail_path,
            local_cache_path = excluded.local_cache_path,
            source_url = excluded.source_url",
        params![
            t.video_id,
            t.title,
            t.uploader,
            t.duration_seconds,
            t.thumbnail_path,
            mode,
            t.quality,
            t.local_cache_path,
            t.source_url,
        ],
    )?;
    conn.query_row(
        "SELECT id FROM youtube_tracks WHERE video_id = ?1 AND mode = ?2 AND quality = ?3",
        params![t.video_id, mode, t.quality],
        |row| row.get(0),
    )
    .map_err(DbError::from)
}

const YOUTUBE_TRACK_SELECT: &str =
    "SELECT id, local_cache_path, title, uploader, duration_seconds, thumbnail_path, video_id FROM youtube_tracks";

/// Aplana una fila de `youtube_tracks` al mismo shape [`Track`] que usa el
/// resto de la UI (`TrackTable`, cola de reproducción, MPRIS) — ver la nota
/// de diseño sobre `origin` en `db::models`. El "formato" se deriva de la
/// extensión real del archivo cacheado, ya que `youtube_tracks` no guarda
/// un contenedor explícito.
fn row_to_youtube_track_as_track(row: &rusqlite::Row) -> rusqlite::Result<Track> {
    let local_cache_path: String = row.get(1)?;
    let format = std::path::Path::new(&local_cache_path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("?")
        .to_string();
    Ok(Track {
        id: row.get(0)?,
        file_path: local_cache_path,
        file_hash: String::new(),
        format,
        title: row.get(2)?,
        album_id: None,
        genre_id: None,
        track_number: None,
        duration_seconds: row.get(4)?,
        artist_name: row.get(3)?,
        album_title: None,
        cover_art_path: row.get(5)?,
        origin: TrackOrigin::Youtube,
        video_id: row.get(6)?,
    })
}

pub fn get_track_by_id(conn: &Connection, id: i64) -> Result<Option<Track>, DbError> {
    conn.query_row(
        &format!("{TRACK_SELECT_WITH_METADATA} WHERE t.id = ?1"),
        params![id],
        row_to_track,
    )
    .optional()
    .map_err(DbError::from)
}

pub fn get_youtube_track_by_id(conn: &Connection, id: i64) -> Result<Option<Track>, DbError> {
    conn.query_row(
        &format!("{YOUTUBE_TRACK_SELECT} WHERE id = ?1"),
        params![id],
        row_to_youtube_track_as_track,
    )
    .optional()
    .map_err(DbError::from)
}

pub fn list_youtube_tracks(conn: &Connection) -> Result<Vec<Track>, DbError> {
    let mut stmt = conn.prepare(&format!("{YOUTUBE_TRACK_SELECT} ORDER BY added_at DESC"))?;
    let rows = stmt.query_map([], row_to_youtube_track_as_track)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
}

/// Ruta cacheada (pista + miniatura, si la tiene) de una pista de YouTube,
/// para que el comando pueda borrar los archivos junto con la fila.
pub fn get_youtube_track_cache_paths(
    conn: &Connection,
    id: i64,
) -> Result<Option<(String, Option<String>)>, DbError> {
    conn.query_row(
        "SELECT local_cache_path, thumbnail_path FROM youtube_tracks WHERE id = ?1",
        params![id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
    .map_err(DbError::from)
}

pub fn delete_youtube_track(conn: &Connection, id: i64) -> Result<(), DbError> {
    conn.execute("DELETE FROM youtube_tracks WHERE id = ?1", params![id])?;
    Ok(())
}

/// URL original con la que se descargó la pista, para poder volver a
/// consultarle a yt-dlp si el video sigue disponible (ver
/// `commands::youtube_commands::check_youtube_track_availability`).
pub fn get_youtube_track_source_url(conn: &Connection, id: i64) -> Result<Option<String>, DbError> {
    conn.query_row(
        "SELECT source_url FROM youtube_tracks WHERE id = ?1",
        params![id],
        |row| row.get(0),
    )
    .optional()
    .map_err(DbError::from)
}

// ---------------------------------------------------------------------
// tags / video_tags / playlists
// ---------------------------------------------------------------------

pub fn get_or_create_tag(conn: &Connection, name: &str) -> Result<i64, DbError> {
    conn.execute(
        "INSERT INTO tags (name) VALUES (?1) ON CONFLICT(name) DO NOTHING",
        params![name],
    )?;
    conn.query_row("SELECT id FROM tags WHERE name = ?1", params![name], |row| {
        row.get(0)
    })
    .map_err(DbError::from)
}

/// Tags de un video de YouTube, keyed por `video_id` (no por
/// `youtube_tracks.id` — ver la nota de diseño en la migración 003).
pub fn get_video_tags(conn: &Connection, video_id: &str) -> Result<Vec<String>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT t.name FROM tags t
         JOIN video_tags vt ON vt.tag_id = t.id
         WHERE vt.video_id = ?1
         ORDER BY t.name",
    )?;
    let rows = stmt.query_map(params![video_id], |row| row.get::<_, String>(0))?;
    rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
}

/// Reemplaza el set completo de tags de un video. Se llama una vez al
/// terminar de descargarlo (precargados desde los keywords de yt-dlp, ver
/// `youtube::download::DownloadedMedia::tags`) y cada vez que el usuario
/// los edita a mano.
pub fn set_video_tags(conn: &Connection, video_id: &str, tags: &[String]) -> Result<(), DbError> {
    conn.execute("DELETE FROM video_tags WHERE video_id = ?1", params![video_id])?;
    for tag in tags {
        let trimmed = tag.trim();
        if trimmed.is_empty() {
            continue;
        }
        let tag_id = get_or_create_tag(conn, trimmed)?;
        conn.execute(
            "INSERT OR IGNORE INTO video_tags (video_id, tag_id) VALUES (?1, ?2)",
            params![video_id, tag_id],
        )?;
    }
    Ok(())
}

fn list_playlist_tags(conn: &Connection, playlist_id: i64) -> Result<Vec<String>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT t.name FROM tags t
         JOIN playlist_tags pt ON pt.tag_id = t.id
         WHERE pt.playlist_id = ?1
         ORDER BY t.name",
    )?;
    let rows = stmt.query_map(params![playlist_id], |row| row.get::<_, String>(0))?;
    rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
}

/// Reemplaza el set completo de tags de una playlist. Nombres vacíos (tras
/// recortar espacios) se ignoran en vez de crear un tag `""`.
pub fn set_playlist_tags(conn: &Connection, playlist_id: i64, tags: &[String]) -> Result<(), DbError> {
    conn.execute(
        "DELETE FROM playlist_tags WHERE playlist_id = ?1",
        params![playlist_id],
    )?;
    for tag in tags {
        let trimmed = tag.trim();
        if trimmed.is_empty() {
            continue;
        }
        let tag_id = get_or_create_tag(conn, trimmed)?;
        conn.execute(
            "INSERT OR IGNORE INTO playlist_tags (playlist_id, tag_id) VALUES (?1, ?2)",
            params![playlist_id, tag_id],
        )?;
    }
    Ok(())
}

fn map_playlist_constraint_violation(e: rusqlite::Error) -> PlaylistError {
    if let rusqlite::Error::SqliteFailure(ref err, _) = e {
        if err.code == rusqlite::ErrorCode::ConstraintViolation {
            return PlaylistError::DuplicateName;
        }
    }
    PlaylistError::Db(DbError::from(e))
}

/// Crea la playlist (nombre obligatorio y único — normativa del module de
/// playlists) con sus tags iniciales. Un nombre repetido es un error
/// tipado (`ERR_PLAYLIST_DUPLICATE_NAME`), no un panic de constraint SQLite.
pub fn create_playlist(conn: &Connection, name: &str, tags: &[String]) -> Result<i64, PlaylistError> {
    conn.execute("INSERT INTO playlists (name) VALUES (?1)", params![name])
        .map_err(map_playlist_constraint_violation)?;
    let id: i64 = conn
        .query_row("SELECT id FROM playlists WHERE name = ?1", params![name], |row| {
            row.get(0)
        })
        .map_err(DbError::from)?;
    set_playlist_tags(conn, id, tags)?;
    Ok(id)
}

pub fn get_playlist(conn: &Connection, id: i64) -> Result<Option<Playlist>, DbError> {
    let name: Option<String> = conn
        .query_row("SELECT name FROM playlists WHERE id = ?1", params![id], |row| {
            row.get(0)
        })
        .optional()?;
    match name {
        Some(name) => Ok(Some(Playlist {
            id,
            name,
            tags: list_playlist_tags(conn, id)?,
        })),
        None => Ok(None),
    }
}

pub fn list_playlists(conn: &Connection) -> Result<Vec<PlaylistSummary>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.name,
                (SELECT COUNT(*) FROM playlist_items pi WHERE pi.playlist_id = p.id) AS item_count
         FROM playlists p
         ORDER BY p.name",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, i64>(2)?,
        ))
    })?;

    let mut summaries = Vec::new();
    for row in rows {
        let (id, name, item_count) = row?;
        let tags = list_playlist_tags(conn, id)?;
        summaries.push(PlaylistSummary {
            id,
            name,
            tags,
            item_count,
        });
    }
    Ok(summaries)
}

pub fn delete_playlist(conn: &Connection, playlist_id: i64) -> Result<(), DbError> {
    conn.execute("DELETE FROM playlists WHERE id = ?1", params![playlist_id])?;
    Ok(())
}

/// Pistas de una playlist en orden, cada una resuelta a su [`Track`] real
/// sea de origen local o de YouTube (ver `source` en `playlist_items`).
/// Un ítem cuya pista referenciada ya no existe (borrada tras agregarse a
/// la lista) se omite en vez de fallar toda la consulta.
pub fn get_playlist_items(conn: &Connection, playlist_id: i64) -> Result<Vec<PlaylistItemTrack>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT id, source, track_id, youtube_track_id FROM playlist_items
         WHERE playlist_id = ?1 ORDER BY position",
    )?;
    let rows = stmt.query_map(params![playlist_id], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Option<i64>>(2)?,
            row.get::<_, Option<i64>>(3)?,
        ))
    })?;

    let mut items = Vec::new();
    for row in rows {
        let (item_id, source, track_id, youtube_track_id) = row?;
        let track = if source == "local" {
            match track_id {
                Some(id) => get_track_by_id(conn, id)?,
                None => None,
            }
        } else {
            match youtube_track_id {
                Some(id) => get_youtube_track_by_id(conn, id)?,
                None => None,
            }
        };
        if let Some(track) = track {
            items.push(PlaylistItemTrack { item_id, track });
        }
    }
    Ok(items)
}

pub fn get_playlist_tracks(conn: &Connection, playlist_id: i64) -> Result<Vec<Track>, DbError> {
    Ok(get_playlist_items(conn, playlist_id)?
        .into_iter()
        .map(|item| item.track)
        .collect())
}

/// Agrega una pista al final de la playlist. `source` es `"local"` o
/// `"youtube"`; `source_track_id` es el id en `tracks` o `youtube_tracks`
/// según corresponda.
pub fn add_track_to_playlist(
    conn: &Connection,
    playlist_id: i64,
    source: &str,
    source_track_id: i64,
) -> Result<i64, DbError> {
    let next_position: i64 = conn.query_row(
        "SELECT COALESCE(MAX(position), -1) + 1 FROM playlist_items WHERE playlist_id = ?1",
        params![playlist_id],
        |row| row.get(0),
    )?;
    let (track_id, youtube_track_id) = if source == "local" {
        (Some(source_track_id), None)
    } else {
        (None, Some(source_track_id))
    };
    conn.execute(
        "INSERT INTO playlist_items (playlist_id, position, source, track_id, youtube_track_id)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![playlist_id, next_position, source, track_id, youtube_track_id],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn remove_playlist_item(conn: &Connection, item_id: i64) -> Result<(), DbError> {
    conn.execute("DELETE FROM playlist_items WHERE id = ?1", params![item_id])?;
    Ok(())
}

/// Reasigna `position` según el orden de `ordered_item_ids` (todos los ids
/// de ítems de la playlist, en el nuevo orden deseado).
pub fn reorder_playlist_items(conn: &Connection, ordered_item_ids: &[i64]) -> Result<(), DbError> {
    for (position, item_id) in ordered_item_ids.iter().enumerate() {
        conn.execute(
            "UPDATE playlist_items SET position = ?1 WHERE id = ?2",
            params![position as i64, item_id],
        )?;
    }
    Ok(())
}

// ---------------------------------------------------------------------
// devices / sync_ledger
// ---------------------------------------------------------------------

pub fn upsert_device(conn: &Connection, device: &Device) -> Result<i64, DbError> {
    conn.execute(
        "INSERT INTO devices (hw_id, alias, sync_mode, target_dir, transcode_enabled, target_format, target_bitrate, marker_id, adb_vendor_id, adb_product_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT(hw_id) DO UPDATE SET
            alias = excluded.alias,
            sync_mode = excluded.sync_mode,
            target_dir = excluded.target_dir,
            transcode_enabled = excluded.transcode_enabled,
            target_format = excluded.target_format,
            target_bitrate = excluded.target_bitrate,
            marker_id = excluded.marker_id,
            adb_vendor_id = excluded.adb_vendor_id,
            adb_product_id = excluded.adb_product_id",
        params![
            device.hw_id,
            device.alias,
            device.sync_mode,
            device.target_dir,
            device.transcode_enabled,
            device.target_format,
            device.target_bitrate,
            device.marker_id,
            device.adb_vendor_id,
            device.adb_product_id,
        ],
    )?;
    let id = conn.query_row(
        "SELECT id FROM devices WHERE hw_id = ?1",
        params![device.hw_id],
        |row| row.get(0),
    )?;
    Ok(id)
}

/// Borra el registro del dispositivo. `sync_ledger.device_id` tiene
/// `ON DELETE CASCADE` (`001_initial_schema.sql`), así que su historial de
/// sincronización se limpia solo — no hace falta un segundo `DELETE`. No
/// toca nada del teléfono en sí, solo el registro local.
pub fn delete_device(conn: &Connection, device_id: i64) -> Result<(), DbError> {
    conn.execute("DELETE FROM devices WHERE id = ?1", params![device_id])?;
    Ok(())
}

pub fn list_devices(conn: &Connection) -> Result<Vec<Device>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT id, hw_id, alias, sync_mode, target_dir, transcode_enabled, target_format, target_bitrate, marker_id, adb_vendor_id, adb_product_id
         FROM devices ORDER BY alias",
    )?;
    let rows = stmt.query_map([], row_to_device)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
}

pub fn get_device_by_hw_id(conn: &Connection, hw_id: &str) -> Result<Option<Device>, DbError> {
    conn.query_row(
        "SELECT id, hw_id, alias, sync_mode, target_dir, transcode_enabled, target_format, target_bitrate, marker_id, adb_vendor_id, adb_product_id
         FROM devices WHERE hw_id = ?1",
        params![hw_id],
        row_to_device,
    )
    .optional()
    .map_err(DbError::from)
}

pub fn get_device(conn: &Connection, id: i64) -> Result<Option<Device>, DbError> {
    conn.query_row(
        "SELECT id, hw_id, alias, sync_mode, target_dir, transcode_enabled, target_format, target_bitrate, marker_id, adb_vendor_id, adb_product_id
         FROM devices WHERE id = ?1",
        params![id],
        row_to_device,
    )
    .optional()
    .map_err(DbError::from)
}

fn row_to_device(row: &rusqlite::Row) -> rusqlite::Result<Device> {
    Ok(Device {
        id: row.get(0)?,
        hw_id: row.get(1)?,
        alias: row.get(2)?,
        sync_mode: row.get(3)?,
        target_dir: row.get(4)?,
        transcode_enabled: row.get(5)?,
        target_format: row.get(6)?,
        target_bitrate: row.get(7)?,
        marker_id: row.get(8)?,
        adb_vendor_id: row.get(9)?,
        adb_product_id: row.get(10)?,
    })
}

/// Hash sincronizado actualmente registrado para (device, track), o `None`
/// si esa pista nunca se sincronizó con ese dispositivo. La comparación
/// contra el hash actual del archivo host es lo que decide si hace falta
/// resincronizar (module 2 / sync::delta).
pub fn get_synced_hash(
    conn: &Connection,
    device_id: i64,
    track_id: i64,
) -> Result<Option<String>, DbError> {
    conn.query_row(
        "SELECT host_file_hash FROM sync_ledger WHERE device_id = ?1 AND track_id = ?2",
        params![device_id, track_id],
        |row| row.get(0),
    )
    .optional()
    .map_err(DbError::from)
}

pub fn record_sync(
    conn: &Connection,
    device_id: i64,
    track_id: i64,
    host_file_hash: &str,
    device_file_path: &str,
) -> Result<(), DbError> {
    conn.execute(
        "INSERT INTO sync_ledger (device_id, track_id, host_file_hash, device_file_path, sync_date)
         VALUES (?1, ?2, ?3, ?4, CURRENT_TIMESTAMP)
         ON CONFLICT(device_id, track_id) DO UPDATE SET
            host_file_hash = excluded.host_file_hash,
            device_file_path = excluded.device_file_path,
            sync_date = CURRENT_TIMESTAMP",
        params![device_id, track_id, host_file_hash, device_file_path],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connection::open_in_memory;

    #[test]
    fn setting_round_trips() {
        let conn = open_in_memory().unwrap();
        assert_eq!(get_setting(&conn, "no_existe").unwrap(), None);
        set_setting(&conn, "locale", "en").unwrap();
        assert_eq!(get_setting(&conn, "locale").unwrap(), Some("en".into()));
    }

    #[test]
    fn delete_setting_removes_a_previously_saved_value() {
        let conn = open_in_memory().unwrap();
        set_setting(&conn, "output_device", "alsa:hw:0,0").unwrap();
        delete_setting(&conn, "output_device").unwrap();
        assert_eq!(get_setting(&conn, "output_device").unwrap(), None);
    }

    #[test]
    fn delete_setting_is_a_no_op_when_the_key_never_existed() {
        let conn = open_in_memory().unwrap();
        delete_setting(&conn, "no_existe").unwrap();
    }

    #[test]
    fn get_or_create_artist_is_idempotent() {
        let conn = open_in_memory().unwrap();
        let id1 = get_or_create_artist(&conn, "Vitrola").unwrap();
        let id2 = get_or_create_artist(&conn, "Vitrola").unwrap();
        assert_eq!(id1, id2);
        assert_eq!(list_artists(&conn).unwrap().len(), 1);
    }

    #[test]
    fn get_or_create_album_distinguishes_null_and_non_null_artist() {
        let conn = open_in_memory().unwrap();
        let artist_id = get_or_create_artist(&conn, "Varios").unwrap();
        let album_with_artist = get_or_create_album(&conn, "Compilado", Some(artist_id)).unwrap();
        let album_without_artist = get_or_create_album(&conn, "Compilado", None).unwrap();
        assert_ne!(album_with_artist, album_without_artist);
        // Idempotencia en ambos casos.
        assert_eq!(
            get_or_create_album(&conn, "Compilado", Some(artist_id)).unwrap(),
            album_with_artist
        );
        assert_eq!(
            get_or_create_album(&conn, "Compilado", None).unwrap(),
            album_without_artist
        );
    }

    #[test]
    fn upsert_track_updates_existing_row_instead_of_duplicating() {
        let conn = open_in_memory().unwrap();
        let track = NewTrack {
            file_path: "/music/a.flac".into(),
            file_hash: "hash1".into(),
            format: "flac".into(),
            title: "Título original".into(),
            album_id: None,
            genre_id: None,
            track_number: Some(1),
            duration_seconds: Some(180),
        };
        let id1 = upsert_track(&conn, &track).unwrap();

        let updated = NewTrack {
            title: "Título corregido".into(),
            file_hash: "hash2".into(),
            ..track
        };
        let id2 = upsert_track(&conn, &updated).unwrap();

        assert_eq!(id1, id2);
        assert_eq!(list_tracks(&conn).unwrap().len(), 1);
        let fetched = get_track_by_path(&conn, "/music/a.flac").unwrap().unwrap();
        assert_eq!(fetched.title, "Título corregido");
        assert_eq!(fetched.file_hash, "hash2");
    }

    #[test]
    fn list_tracks_resolves_primary_artist_album_and_cover_via_join() {
        let conn = open_in_memory().unwrap();
        let artist_id = get_or_create_artist(&conn, "Pink Floyd").unwrap();
        let album_id = get_or_create_album(&conn, "The Wall", Some(artist_id)).unwrap();
        set_album_cover_if_missing(&conn, album_id, "/covers/the-wall.jpg").unwrap();

        let track_id = upsert_track(
            &conn,
            &NewTrack {
                file_path: "/music/wall/01.flac".into(),
                file_hash: "hash".into(),
                format: "flac".into(),
                title: "Another Brick in the Wall".into(),
                album_id: Some(album_id),
                genre_id: None,
                track_number: Some(1),
                duration_seconds: Some(240),
            },
        )
        .unwrap();
        link_track_artist(&conn, track_id, artist_id, true).unwrap();

        let track = list_tracks(&conn).unwrap().into_iter().next().unwrap();
        assert_eq!(track.artist_name, Some("Pink Floyd".to_string()));
        assert_eq!(track.album_title, Some("The Wall".to_string()));
        assert_eq!(track.cover_art_path, Some("/covers/the-wall.jpg".to_string()));

        // get_track_by_path debe resolver exactamente lo mismo.
        let by_path = get_track_by_path(&conn, "/music/wall/01.flac").unwrap().unwrap();
        assert_eq!(by_path, track);
    }

    #[test]
    fn list_tracks_leaves_metadata_none_without_album_or_artist() {
        let conn = open_in_memory().unwrap();
        upsert_track(
            &conn,
            &NewTrack {
                file_path: "/music/orphan.flac".into(),
                file_hash: "hash".into(),
                format: "flac".into(),
                title: "Sin álbum".into(),
                album_id: None,
                genre_id: None,
                track_number: None,
                duration_seconds: None,
            },
        )
        .unwrap();

        let track = list_tracks(&conn).unwrap().into_iter().next().unwrap();
        assert_eq!(track.artist_name, None);
        assert_eq!(track.album_title, None);
        assert_eq!(track.cover_art_path, None);
    }

    #[test]
    fn list_albums_with_details_resolves_artist_name_and_track_count() {
        let conn = open_in_memory().unwrap();
        let artist_id = get_or_create_artist(&conn, "Daft Punk").unwrap();
        let album_id = get_or_create_album(&conn, "Discovery", Some(artist_id)).unwrap();
        set_album_cover_if_missing(&conn, album_id, "/covers/discovery.jpg").unwrap();
        for (n, title) in [(1, "One More Time"), (2, "Aerodynamic")] {
            upsert_track(
                &conn,
                &NewTrack {
                    file_path: format!("/music/discovery/{n}.flac"),
                    file_hash: format!("hash{n}"),
                    format: "flac".into(),
                    title: title.into(),
                    album_id: Some(album_id),
                    genre_id: None,
                    track_number: Some(n),
                    duration_seconds: Some(200),
                },
            )
            .unwrap();
        }

        let albums = list_albums_with_details(&conn).unwrap();
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].title, "Discovery");
        assert_eq!(albums[0].artist_names, vec!["Daft Punk".to_string()]);
        assert_eq!(albums[0].cover_art_path, Some("/covers/discovery.jpg".to_string()));
        assert_eq!(albums[0].track_count, 2);
    }

    #[test]
    fn list_albums_with_details_merges_rows_sharing_a_title_across_artists() {
        // `get_or_create_album` separa filas por (title, artist_id): un
        // álbum compilatorio con una pista principal por banda (p. ej.
        // una banda sonora de ritmo-juego) termina con una fila de
        // `albums` distinta por banda. La grilla debe mostrar eso como
        // UNA sola tarjeta con todas las bandas listadas, no una tarjeta
        // repetida por banda.
        let conn = open_in_memory().unwrap();
        let afterglow = get_or_create_artist(&conn, "Afterglow").unwrap();
        let roselia = get_or_create_artist(&conn, "Roselia").unwrap();
        let album_afterglow = get_or_create_album(&conn, "Girls Band Party", Some(afterglow)).unwrap();
        let album_roselia = get_or_create_album(&conn, "Girls Band Party", Some(roselia)).unwrap();
        set_album_cover_if_missing(&conn, album_roselia, "/covers/gbp.jpg").unwrap();

        upsert_track(
            &conn,
            &NewTrack {
                file_path: "/music/gbp/1.flac".into(),
                file_hash: "hash1".into(),
                format: "flac".into(),
                title: "Track A".into(),
                album_id: Some(album_afterglow),
                genre_id: None,
                track_number: Some(1),
                duration_seconds: Some(200),
            },
        )
        .unwrap();
        upsert_track(
            &conn,
            &NewTrack {
                file_path: "/music/gbp/2.flac".into(),
                file_hash: "hash2".into(),
                format: "flac".into(),
                title: "Track B".into(),
                album_id: Some(album_roselia),
                genre_id: None,
                track_number: Some(2),
                duration_seconds: Some(200),
            },
        )
        .unwrap();

        let albums = list_albums_with_details(&conn).unwrap();
        assert_eq!(albums.len(), 1, "debe fusionarse en una sola tarjeta");
        assert_eq!(albums[0].title, "Girls Band Party");
        assert_eq!(
            albums[0].artist_names,
            vec!["Afterglow".to_string(), "Roselia".to_string()]
        );
        assert_eq!(albums[0].cover_art_path, Some("/covers/gbp.jpg".to_string()));
        assert_eq!(albums[0].track_count, 2);

        // Y el detalle (por título) debe traer las pistas de ambas filas.
        let tracks = list_tracks_by_album(&conn, "Girls Band Party").unwrap();
        assert_eq!(tracks.len(), 2);
    }

    #[test]
    fn list_artists_with_details_counts_via_track_artists() {
        let conn = open_in_memory().unwrap();
        let artist_id = get_or_create_artist(&conn, "Daft Punk").unwrap();
        let album_id = get_or_create_album(&conn, "Discovery", Some(artist_id)).unwrap();
        let track_id = upsert_track(
            &conn,
            &NewTrack {
                file_path: "/music/discovery/1.flac".into(),
                file_hash: "hash1".into(),
                format: "flac".into(),
                title: "One More Time".into(),
                album_id: Some(album_id),
                genre_id: None,
                track_number: Some(1),
                duration_seconds: Some(200),
            },
        )
        .unwrap();
        link_track_artist(&conn, track_id, artist_id, true).unwrap();

        let artists = list_artists_with_details(&conn).unwrap();
        assert_eq!(artists.len(), 1);
        assert_eq!(artists[0].name, "Daft Punk");
        assert_eq!(artists[0].album_count, 1);
        assert_eq!(artists[0].track_count, 1);
    }

    #[test]
    fn list_tracks_by_album_and_artist_filter_correctly() {
        let conn = open_in_memory().unwrap();
        let artist_id = get_or_create_artist(&conn, "Daft Punk").unwrap();
        let album_id = get_or_create_album(&conn, "Discovery", Some(artist_id)).unwrap();
        let other_album_id = get_or_create_album(&conn, "Homework", Some(artist_id)).unwrap();
        let track_id = upsert_track(
            &conn,
            &NewTrack {
                file_path: "/music/discovery/1.flac".into(),
                file_hash: "hash1".into(),
                format: "flac".into(),
                title: "One More Time".into(),
                album_id: Some(album_id),
                genre_id: None,
                track_number: Some(1),
                duration_seconds: Some(200),
            },
        )
        .unwrap();
        link_track_artist(&conn, track_id, artist_id, true).unwrap();
        upsert_track(
            &conn,
            &NewTrack {
                file_path: "/music/homework/1.flac".into(),
                file_hash: "hash2".into(),
                format: "flac".into(),
                title: "Da Funk".into(),
                album_id: Some(other_album_id),
                genre_id: None,
                track_number: Some(1),
                duration_seconds: Some(200),
            },
        )
        .unwrap();

        let by_album = list_tracks_by_album(&conn, "Discovery").unwrap();
        assert_eq!(by_album.len(), 1);
        assert_eq!(by_album[0].title, "One More Time");

        let by_artist = list_tracks_by_artist(&conn, artist_id).unwrap();
        assert_eq!(by_artist.len(), 1);
        assert_eq!(by_artist[0].title, "One More Time");
    }

    #[test]
    fn sync_ledger_round_trips_and_defaults_to_none() {
        let conn = open_in_memory().unwrap();
        let device = Device {
            id: 0,
            hw_id: "USB-1234".into(),
            alias: "Mi teléfono".into(),
            sync_mode: "mtp".into(),
            target_dir: "/Music".into(),
            transcode_enabled: false,
            target_format: None,
            target_bitrate: None,
            marker_id: None,
            adb_vendor_id: None,
            adb_product_id: None,
        };
        let device_id = upsert_device(&conn, &device).unwrap();

        let track = NewTrack {
            file_path: "/music/b.flac".into(),
            file_hash: "hash-host".into(),
            format: "flac".into(),
            title: "B".into(),
            album_id: None,
            genre_id: None,
            track_number: None,
            duration_seconds: None,
        };
        let track_id = upsert_track(&conn, &track).unwrap();

        assert_eq!(get_synced_hash(&conn, device_id, track_id).unwrap(), None);

        record_sync(&conn, device_id, track_id, "hash-host", "/sdcard/b.flac").unwrap();
        assert_eq!(
            get_synced_hash(&conn, device_id, track_id).unwrap(),
            Some("hash-host".into())
        );
    }

    #[test]
    fn deleting_device_cascades_to_sync_ledger() {
        let conn = open_in_memory().unwrap();
        let device = Device {
            id: 0,
            hw_id: "USB-CASCADE".into(),
            alias: "Dispositivo".into(),
            sync_mode: "adb".into(),
            target_dir: "/Music".into(),
            transcode_enabled: false,
            target_format: None,
            target_bitrate: None,
            marker_id: None,
            adb_vendor_id: None,
            adb_product_id: None,
        };
        let device_id = upsert_device(&conn, &device).unwrap();
        let track = NewTrack {
            file_path: "/music/c.flac".into(),
            file_hash: "h".into(),
            format: "flac".into(),
            title: "C".into(),
            album_id: None,
            genre_id: None,
            track_number: None,
            duration_seconds: None,
        };
        let track_id = upsert_track(&conn, &track).unwrap();
        record_sync(&conn, device_id, track_id, "h", "/sdcard/c.flac").unwrap();

        conn.execute("DELETE FROM devices WHERE id = ?1", params![device_id])
            .unwrap();

        assert_eq!(get_synced_hash(&conn, device_id, track_id).unwrap(), None);
    }

    fn sample_youtube_track(conn: &Connection, video_id: &str) -> i64 {
        insert_youtube_track(
            conn,
            &NewYoutubeTrack {
                video_id,
                title: "Un video",
                uploader: Some("Alguien"),
                duration_seconds: Some(180),
                thumbnail_path: Some("/cache/thumb.jpg"),
                mode: DownloadMode::Audio,
                quality: "best",
                local_cache_path: "/cache/video.m4a",
                source_url: "https://youtube.com/watch?v=abc",
            },
        )
        .unwrap()
    }

    #[test]
    fn youtube_track_carries_its_video_id_for_tag_editing() {
        let conn = open_in_memory().unwrap();
        sample_youtube_track(&conn, "abc123");
        let tracks = list_youtube_tracks(&conn).unwrap();
        assert_eq!(tracks[0].video_id.as_deref(), Some("abc123"));
    }

    #[test]
    fn local_tracks_have_no_video_id() {
        let conn = open_in_memory().unwrap();
        upsert_track(
            &conn,
            &NewTrack {
                file_path: "/music/a.flac".into(),
                file_hash: "hash-a".into(),
                format: "flac".into(),
                title: "Pista local".into(),
                album_id: None,
                genre_id: None,
                track_number: None,
                duration_seconds: None,
            },
        )
        .unwrap();
        assert_eq!(list_tracks(&conn).unwrap()[0].video_id, None);
    }

    #[test]
    fn get_youtube_track_source_url_returns_the_original_url() {
        let conn = open_in_memory().unwrap();
        let id = sample_youtube_track(&conn, "abc123");
        assert_eq!(
            get_youtube_track_source_url(&conn, id).unwrap(),
            Some("https://youtube.com/watch?v=abc".to_string())
        );
    }

    #[test]
    fn video_tags_round_trip_and_can_be_replaced() {
        let conn = open_in_memory().unwrap();
        set_video_tags(&conn, "abc123", &["rock".to_string(), "80s".to_string()]).unwrap();
        assert_eq!(
            get_video_tags(&conn, "abc123").unwrap(),
            vec!["80s".to_string(), "rock".to_string()]
        );

        set_video_tags(&conn, "abc123", &["pop".to_string(), "  ".to_string()]).unwrap();
        assert_eq!(get_video_tags(&conn, "abc123").unwrap(), vec!["pop".to_string()]);
    }

    #[test]
    fn video_tags_are_shared_with_the_playlist_tags_vocabulary() {
        let conn = open_in_memory().unwrap();
        create_playlist(&conn, "Favoritas", &["rock".to_string()]).unwrap();
        set_video_tags(&conn, "abc123", &["rock".to_string()]).unwrap();
        // Un solo tag "rock" en la tabla `tags`, reutilizado por ambos.
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM tags WHERE name = 'rock'", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn insert_youtube_track_is_idempotent_per_video_mode_and_quality() {
        let conn = open_in_memory().unwrap();
        let id1 = sample_youtube_track(&conn, "abc123");
        let id2 = sample_youtube_track(&conn, "abc123");
        assert_eq!(id1, id2);
        assert_eq!(list_youtube_tracks(&conn).unwrap().len(), 1);
    }

    #[test]
    fn youtube_tracks_are_flattened_to_track_with_youtube_origin() {
        let conn = open_in_memory().unwrap();
        sample_youtube_track(&conn, "abc123");
        let tracks = list_youtube_tracks(&conn).unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].origin, TrackOrigin::Youtube);
        assert_eq!(tracks[0].artist_name.as_deref(), Some("Alguien"));
        assert_eq!(tracks[0].format, "m4a");
    }

    #[test]
    fn deleting_a_youtube_track_removes_it_from_the_list() {
        let conn = open_in_memory().unwrap();
        let id = sample_youtube_track(&conn, "abc123");
        delete_youtube_track(&conn, id).unwrap();
        assert!(list_youtube_tracks(&conn).unwrap().is_empty());
    }

    #[test]
    fn create_playlist_requires_a_unique_name() {
        let conn = open_in_memory().unwrap();
        create_playlist(&conn, "Favoritas", &["rock".to_string()]).unwrap();
        let result = create_playlist(&conn, "Favoritas", &[]);
        assert!(matches!(result, Err(PlaylistError::DuplicateName)));
    }

    #[test]
    fn create_playlist_persists_its_tags() {
        let conn = open_in_memory().unwrap();
        let id = create_playlist(&conn, "Favoritas", &["rock".to_string(), "80s".to_string()]).unwrap();
        let playlist = get_playlist(&conn, id).unwrap().unwrap();
        assert_eq!(playlist.tags, vec!["80s".to_string(), "rock".to_string()]);
    }

    #[test]
    fn set_playlist_tags_replaces_the_previous_set() {
        let conn = open_in_memory().unwrap();
        let id = create_playlist(&conn, "Favoritas", &["rock".to_string()]).unwrap();
        set_playlist_tags(&conn, id, &["pop".to_string(), "  ".to_string()]).unwrap();
        let playlist = get_playlist(&conn, id).unwrap().unwrap();
        assert_eq!(playlist.tags, vec!["pop".to_string()]);
    }

    #[test]
    fn playlist_combines_local_and_youtube_tracks_in_order() {
        let conn = open_in_memory().unwrap();
        let playlist_id = create_playlist(&conn, "Mixta", &[]).unwrap();

        let local_track_id = upsert_track(
            &conn,
            &NewTrack {
                file_path: "/music/a.flac".into(),
                file_hash: "hash-a".into(),
                format: "flac".into(),
                title: "Pista local".into(),
                album_id: None,
                genre_id: None,
                track_number: None,
                duration_seconds: None,
            },
        )
        .unwrap();
        let youtube_track_id = sample_youtube_track(&conn, "abc123");

        add_track_to_playlist(&conn, playlist_id, "local", local_track_id).unwrap();
        add_track_to_playlist(&conn, playlist_id, "youtube", youtube_track_id).unwrap();

        let tracks = get_playlist_tracks(&conn, playlist_id).unwrap();
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].origin, TrackOrigin::Local);
        assert_eq!(tracks[1].origin, TrackOrigin::Youtube);
    }

    #[test]
    fn reorder_playlist_items_changes_playback_order() {
        let conn = open_in_memory().unwrap();
        let playlist_id = create_playlist(&conn, "Mixta", &[]).unwrap();
        let first = sample_youtube_track(&conn, "first");
        let second = sample_youtube_track(&conn, "second");
        let item1 = add_track_to_playlist(&conn, playlist_id, "youtube", first).unwrap();
        let item2 = add_track_to_playlist(&conn, playlist_id, "youtube", second).unwrap();

        reorder_playlist_items(&conn, &[item2, item1]).unwrap();

        let items = get_playlist_items(&conn, playlist_id).unwrap();
        assert_eq!(items[0].item_id, item2);
        assert_eq!(items[1].item_id, item1);
    }

    #[test]
    fn removing_a_playlist_item_does_not_delete_the_underlying_track() {
        let conn = open_in_memory().unwrap();
        let playlist_id = create_playlist(&conn, "Mixta", &[]).unwrap();
        let youtube_track_id = sample_youtube_track(&conn, "abc123");
        let item_id = add_track_to_playlist(&conn, playlist_id, "youtube", youtube_track_id).unwrap();

        remove_playlist_item(&conn, item_id).unwrap();

        assert!(get_playlist_tracks(&conn, playlist_id).unwrap().is_empty());
        assert_eq!(list_youtube_tracks(&conn).unwrap().len(), 1);
    }

    #[test]
    fn deleting_a_playlist_cascades_to_its_items_and_tags() {
        let conn = open_in_memory().unwrap();
        let playlist_id = create_playlist(&conn, "Mixta", &["rock".to_string()]).unwrap();
        let youtube_track_id = sample_youtube_track(&conn, "abc123");
        add_track_to_playlist(&conn, playlist_id, "youtube", youtube_track_id).unwrap();

        delete_playlist(&conn, playlist_id).unwrap();

        assert!(list_playlists(&conn).unwrap().is_empty());
    }
}
