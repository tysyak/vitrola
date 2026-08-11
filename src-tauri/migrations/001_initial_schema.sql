-- Migración inicial (M1). Basada en ddl.sql del repo.
--
-- NOTA: `PRAGMA foreign_keys = ON;` se omite aquí a propósito: es un ajuste
-- por-conexión que SQLite no permite cambiar dentro de una transacción, y
-- rusqlite_migration envuelve cada migración en BEGIN...COMMIT. Se aplica
-- en su lugar en db::connection::configure() justo después de abrir cada
-- conexión, antes de correr las migraciones.

-- ==========================================
-- 1. CONFIGURACIÓN Y ESTADO DE LA APP
-- ==========================================
CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
);

INSERT OR IGNORE INTO app_settings (key, value) VALUES ('locale', 'es');
INSERT OR IGNORE INTO app_settings (key, value) VALUES ('theme', 'dark');

-- ==========================================
-- 2. ENTIDADES PRINCIPALES (METADATOS)
-- ==========================================
CREATE TABLE IF NOT EXISTS artists (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT UNIQUE NOT NULL
);

CREATE TABLE IF NOT EXISTS genres (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT UNIQUE NOT NULL
);

CREATE TABLE IF NOT EXISTS albums (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    artist_id INTEGER,
    release_year INTEGER,
    cover_art_path TEXT,
    FOREIGN KEY (artist_id) REFERENCES artists(id)
);

-- ==========================================
-- 3. NÚCLEO DE LA BIBLIOTECA
-- ==========================================
CREATE TABLE IF NOT EXISTS tracks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    file_path TEXT UNIQUE NOT NULL,
    file_hash TEXT NOT NULL,
    format TEXT NOT NULL,
    title TEXT NOT NULL,
    album_id INTEGER,
    genre_id INTEGER,
    track_number INTEGER,
    duration_seconds INTEGER,
    last_modified DATETIME DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (album_id) REFERENCES albums(id),
    FOREIGN KEY (genre_id) REFERENCES genres(id)
);

-- Relación N:M para soportar múltiples artistas por pista (Featurings)
CREATE TABLE IF NOT EXISTS track_artists (
    track_id INTEGER NOT NULL,
    artist_id INTEGER NOT NULL,
    is_primary BOOLEAN DEFAULT 1,
    PRIMARY KEY (track_id, artist_id),
    FOREIGN KEY (track_id) REFERENCES tracks(id) ON DELETE CASCADE,
    FOREIGN KEY (artist_id) REFERENCES artists(id) ON DELETE CASCADE
);

-- ==========================================
-- 4. DISPOSITIVOS Y PERFILES DE TRANSCODIFICACIÓN
-- ==========================================
CREATE TABLE IF NOT EXISTS devices (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    hw_id TEXT UNIQUE NOT NULL,
    alias TEXT NOT NULL,
    sync_mode TEXT NOT NULL,
    target_dir TEXT NOT NULL,
    transcode_enabled BOOLEAN NOT NULL DEFAULT 0,
    target_format TEXT,
    target_bitrate INTEGER
);

-- ==========================================
-- 5. REGISTRO DE SINCRONIZACIÓN (LEDGER)
-- ==========================================
CREATE TABLE IF NOT EXISTS sync_ledger (
    device_id INTEGER NOT NULL,
    track_id INTEGER NOT NULL,
    host_file_hash TEXT NOT NULL,
    device_file_path TEXT NOT NULL,
    sync_date DATETIME DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (device_id, track_id),
    FOREIGN KEY (device_id) REFERENCES devices(id) ON DELETE CASCADE,
    FOREIGN KEY (track_id) REFERENCES tracks(id) ON DELETE CASCADE
);

-- ==========================================
-- 6. ÍNDICES DE OPTIMIZACIÓN
-- ==========================================
CREATE INDEX IF NOT EXISTS idx_tracks_hash ON tracks(file_hash);
CREATE INDEX IF NOT EXISTS idx_albums_artist ON albums(artist_id);
CREATE INDEX IF NOT EXISTS idx_ledger_hash ON sync_ledger(host_file_hash);
