use rusqlite::{params, Connection, OptionalExtension};

use crate::error::DbError;

use super::models::{Album, Artist, Device, NewTrack, Track};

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
    })
}

// ---------------------------------------------------------------------
// devices / sync_ledger
// ---------------------------------------------------------------------

pub fn upsert_device(conn: &Connection, device: &Device) -> Result<i64, DbError> {
    conn.execute(
        "INSERT INTO devices (hw_id, alias, sync_mode, target_dir, transcode_enabled, target_format, target_bitrate)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(hw_id) DO UPDATE SET
            alias = excluded.alias,
            sync_mode = excluded.sync_mode,
            target_dir = excluded.target_dir,
            transcode_enabled = excluded.transcode_enabled,
            target_format = excluded.target_format,
            target_bitrate = excluded.target_bitrate",
        params![
            device.hw_id,
            device.alias,
            device.sync_mode,
            device.target_dir,
            device.transcode_enabled,
            device.target_format,
            device.target_bitrate,
        ],
    )?;
    let id = conn.query_row(
        "SELECT id FROM devices WHERE hw_id = ?1",
        params![device.hw_id],
        |row| row.get(0),
    )?;
    Ok(id)
}

pub fn list_devices(conn: &Connection) -> Result<Vec<Device>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT id, hw_id, alias, sync_mode, target_dir, transcode_enabled, target_format, target_bitrate
         FROM devices ORDER BY alias",
    )?;
    let rows = stmt.query_map([], row_to_device)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
}

pub fn get_device_by_hw_id(conn: &Connection, hw_id: &str) -> Result<Option<Device>, DbError> {
    conn.query_row(
        "SELECT id, hw_id, alias, sync_mode, target_dir, transcode_enabled, target_format, target_bitrate
         FROM devices WHERE hw_id = ?1",
        params![hw_id],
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
    fn get_or_create_artist_is_idempotent() {
        let conn = open_in_memory().unwrap();
        let id1 = get_or_create_artist(&conn, "Furina").unwrap();
        let id2 = get_or_create_artist(&conn, "Furina").unwrap();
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
}
