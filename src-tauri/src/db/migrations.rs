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
    ])
}

/// Verifica la versión de esquema aplicada contra la compilada en el
/// binario y aplica las migraciones pendientes dentro de una transacción.
pub fn migrate_to_latest(conn: &mut Connection) -> Result<(), DbError> {
    migrations().to_latest(conn)?;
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
            Some("dark".to_string())
        );
    }
}
