-- Migración 002: sección de YouTube (module nuevo, fuera del spec original)
-- y listas de reproducción propias con tags.
--
-- Las pistas de YouTube viven en su propia tabla (no en `tracks`, que
-- representa archivos reales escaneados por el Importer con hash blake3):
-- por ahora la biblioteca local y la de YouTube no se mezclan a propósito.
CREATE TABLE IF NOT EXISTS youtube_tracks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    video_id TEXT NOT NULL,
    title TEXT NOT NULL,
    uploader TEXT,
    duration_seconds INTEGER,
    thumbnail_path TEXT,
    mode TEXT NOT NULL CHECK (mode IN ('audio', 'video')),
    quality TEXT,
    local_cache_path TEXT NOT NULL,
    source_url TEXT NOT NULL,
    added_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (video_id, mode, quality)
);

CREATE TABLE IF NOT EXISTS playlists (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT UNIQUE NOT NULL,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS tags (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT UNIQUE NOT NULL
);

CREATE TABLE IF NOT EXISTS playlist_tags (
    playlist_id INTEGER NOT NULL,
    tag_id INTEGER NOT NULL,
    PRIMARY KEY (playlist_id, tag_id),
    FOREIGN KEY (playlist_id) REFERENCES playlists(id) ON DELETE CASCADE,
    FOREIGN KEY (tag_id) REFERENCES tags(id) ON DELETE CASCADE
);

-- Fila polimórfica: `source` determina cuál de los dos FK nullable aplica,
-- permitiendo que una misma playlist combine pistas locales y de YouTube.
CREATE TABLE IF NOT EXISTS playlist_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    playlist_id INTEGER NOT NULL,
    position INTEGER NOT NULL,
    source TEXT NOT NULL CHECK (source IN ('local', 'youtube')),
    track_id INTEGER,
    youtube_track_id INTEGER,
    FOREIGN KEY (playlist_id) REFERENCES playlists(id) ON DELETE CASCADE,
    FOREIGN KEY (track_id) REFERENCES tracks(id) ON DELETE CASCADE,
    FOREIGN KEY (youtube_track_id) REFERENCES youtube_tracks(id) ON DELETE CASCADE,
    CHECK (
        (source = 'local' AND track_id IS NOT NULL AND youtube_track_id IS NULL)
        OR (source = 'youtube' AND youtube_track_id IS NOT NULL AND track_id IS NULL)
    )
);

CREATE INDEX IF NOT EXISTS idx_playlist_items_playlist ON playlist_items(playlist_id);
