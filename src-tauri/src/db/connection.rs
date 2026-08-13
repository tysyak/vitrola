use std::path::Path;

use rusqlite::Connection;

use crate::error::DbError;

use super::migrations::{backup_before_migration, migrate_to_latest};

/// Abre (o crea) la base de datos SQLite en `path`, aplica los PRAGMA
/// necesarios, respalda el archivo si hay migraciones pendientes por
/// aplicar (ver `backup_before_migration`) y corre esas migraciones hasta
/// la última versión.
pub fn open<P: AsRef<Path>>(path: P) -> Result<Connection, DbError> {
    let path = path.as_ref();
    let mut conn = Connection::open(path)?;
    configure(&conn)?;
    backup_before_migration(&conn, path)?;
    migrate_to_latest(&mut conn)?;
    Ok(conn)
}

/// Igual que [`open`] pero en memoria, pensado para tests.
pub fn open_in_memory() -> Result<Connection, DbError> {
    let mut conn = Connection::open_in_memory()?;
    configure(&conn)?;
    migrate_to_latest(&mut conn)?;
    Ok(conn)
}

/// PRAGMAs por-conexión. `foreign_keys` no puede vivir en el SQL de
/// migración (no es válido dentro de una transacción), así que se aplica
/// aquí, en cada apertura de conexión, antes de correr las migraciones.
fn configure(conn: &Connection) -> Result<(), DbError> {
    conn.pragma_update(None, "foreign_keys", true)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_in_memory_enables_foreign_keys() {
        let conn = open_in_memory().unwrap();
        let fk_enabled: i64 = conn
            .pragma_query_value(None, "foreign_keys", |row| row.get(0))
            .unwrap();
        assert_eq!(fk_enabled, 1);
    }

    #[test]
    fn open_on_disk_uses_wal_journal_mode() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let conn = open(&db_path).unwrap();
        let mode: String = conn
            .pragma_query_value(None, "journal_mode", |row| row.get(0))
            .unwrap();
        assert_eq!(mode.to_lowercase(), "wal");
    }

    #[test]
    fn foreign_key_violations_are_rejected() {
        let conn = open_in_memory().unwrap();
        // tracks.album_id referencia albums(id); 9999 no existe.
        let result = conn.execute(
            "INSERT INTO tracks (file_path, file_hash, format, title, album_id)
             VALUES ('/x.flac', 'hash', 'flac', 'Título', 9999)",
            [],
        );
        assert!(result.is_err(), "se esperaba violación de clave foránea");
    }
}
