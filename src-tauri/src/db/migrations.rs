use std::path::Path;

use rusqlite::Connection;
use rusqlite_migration::{Migrations, M};

use crate::error::DbError;

/// Lista ordenada de migraciones forward-only. Añadir una nueva versión de
/// esquema significa crear `migrations/00N_*.sql` y agregar un `M::up(...)`
/// aquí — nunca editar una migración ya publicada.
pub fn migrations() -> Migrations<'static> {
    Migrations::new(vec![
        M::up(include_str!("../../migrations/001_initial_schema.sql")),
        M::up(include_str!(
            "../../migrations/002_youtube_and_playlists.sql"
        )),
        M::up(include_str!("../../migrations/003_video_tags.sql")),
        M::up(include_str!("../../migrations/004_default_theme_ocean.sql")),
        M::up(include_str!("../../migrations/005_device_marker.sql")),
        M::up(include_str!("../../migrations/006_adb_device_identity.sql")),
    ])
}

/// Verifica la versión de esquema aplicada contra la compilada en el
/// binario y aplica las migraciones pendientes dentro de una transacción.
pub fn migrate_to_latest(conn: &mut Connection) -> Result<(), DbError> {
    migrations().to_latest(conn)?;
    Ok(())
}

/// Copia `db_path` a `<db_path>.bak-v{N}` (N = versión de esquema actual)
/// antes de aplicar migraciones pendientes. Cada migración ya corre dentro
/// de su propia transacción (si falla, `rusqlite_migration` la revierte
/// sola), pero esto además deja un respaldo aparte por si una migración
/// futura, ya aplicada con éxito, resultara tener un bug de todos modos —
/// algo que un rollback transaccional no puede cubrir.
///
/// No hace nada si no hay ninguna migración pendiente (arranque normal ya
/// al día) ni si la versión actual es 0 (`SchemaVersion::NoneSet`): eso es
/// una base recién creada, sin nada previo que proteger — importa
/// distinguirlo por versión y no por si el archivo ya existe en disco,
/// porque `Connection::open` crea el archivo (vacío) antes de llegar acá
/// incluso en un primer arranque, así que "el archivo existe" no alcanza
/// para saber si había algo real adentro.
pub fn backup_before_migration(conn: &Connection, db_path: &Path) -> Result<(), DbError> {
    let migrations = migrations();
    if migrations.pending_migrations(conn)? == 0 {
        return Ok(());
    }

    let current_version: usize = migrations.current_version(conn)?.into();
    if current_version == 0 {
        return Ok(());
    }

    // Sin esto, un WAL todavía no volcado al archivo principal dejaría la
    // copia de abajo incompleta (le faltarían commits recientes).
    conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;

    let backup_name = format!(
        "{}.bak-v{current_version}",
        db_path.file_name().and_then(|n| n.to_str()).unwrap_or("vitrola.db")
    );
    let backup_path = db_path.with_file_name(backup_name);
    std::fs::copy(db_path, &backup_path)?;
    log::info!(
        "Respaldo de la base de datos antes de migrar: {}",
        backup_path.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::queries;

    #[test]
    fn migrating_twice_is_a_no_op() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        migrate_to_latest(&mut conn).unwrap();
        // Debe ser idempotente: correrla de nuevo sobre una conexión ya
        // migrada no debe fallar ni reaplicar nada.
        migrate_to_latest(&mut conn).unwrap();
    }

    #[test]
    fn seed_settings_exist_after_migration() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        migrate_to_latest(&mut conn).unwrap();

        assert_eq!(
            queries::get_setting(&conn, "locale").unwrap(),
            Some("es".to_string())
        );
        assert_eq!(
            queries::get_setting(&conn, "theme").unwrap(),
            Some("ocean".to_string())
        );
    }

    #[test]
    fn migration_004_promotes_the_seeded_dark_default_to_ocean() {
        // Simula una base creada antes de que existiera la migración 004
        // (`theme` todavía en el valor semillado por 001): al migrar a la
        // última versión, el default pasa a "ocean".
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        migrations().to_version(&mut conn, 3).unwrap();
        assert_eq!(queries::get_setting(&conn, "theme").unwrap(), Some("dark".to_string()));

        migrate_to_latest(&mut conn).unwrap();
        assert_eq!(queries::get_setting(&conn, "theme").unwrap(), Some("ocean".to_string()));
    }

    #[test]
    fn migration_004_does_not_override_an_explicitly_chosen_theme() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        migrations().to_version(&mut conn, 3).unwrap();
        queries::set_setting(&conn, "theme", "light").unwrap();

        migrate_to_latest(&mut conn).unwrap();
        assert_eq!(queries::get_setting(&conn, "theme").unwrap(), Some("light".to_string()));
    }

    #[test]
    fn backup_before_migration_does_nothing_for_a_brand_new_database() {
        // Una conexión recién creada está en versión 0 (`NoneSet`): no hay
        // nada previo que valga la pena proteger, aunque el archivo ya
        // exista en disco (`Connection::open` lo crea antes de que se
        // pueda chequear nada).
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("nueva.db");
        let conn = Connection::open(&db_path).unwrap();
        backup_before_migration(&conn, &db_path).unwrap();

        let entries: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains(".bak-"))
            .collect();
        assert!(entries.is_empty(), "no debería respaldar una base sin versión previa: {entries:?}");
    }

    #[test]
    fn backup_before_migration_does_nothing_when_already_up_to_date() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("vitrola.db");
        crate::db::connection::open(&db_path).unwrap(); // ya queda en la última versión

        let conn = Connection::open(&db_path).unwrap();
        backup_before_migration(&conn, &db_path).unwrap();

        let entries: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains(".bak-"))
            .collect();
        assert!(entries.is_empty(), "no debería haber respaldos en un arranque ya al día: {entries:?}");
    }

    #[test]
    fn backup_before_migration_copies_the_file_when_there_are_pending_migrations() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("vitrola.db");

        // Migra a la última versión y después "retrocede" el user_version a
        // mano, simulando una base creada por una versión vieja del binario
        // que todavía no conoce las migraciones más nuevas.
        {
            let conn = crate::db::connection::open(&db_path).unwrap();
            conn.pragma_update(None, "user_version", 1).unwrap();
        }

        let conn = Connection::open(&db_path).unwrap();
        backup_before_migration(&conn, &db_path).unwrap();

        let backup_path = dir.path().join("vitrola.db.bak-v1");
        assert!(backup_path.exists(), "se esperaba un respaldo en {}", backup_path.display());
    }
}
