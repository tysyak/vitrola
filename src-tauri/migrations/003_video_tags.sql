-- Migración 003: tags por video de YouTube (module YouTube), independientes
-- de los tags de playlist (`playlist_tags`) pero reutilizando la misma
-- tabla `tags` para no tener dos vocabularios distintos.
--
-- Se indexa por `video_id` (texto), no por `youtube_tracks.id`: el mismo
-- video puede tener varias filas en `youtube_tracks` (una por combinación
-- de modo/calidad descargada) y los tags describen al video, no a un
-- artefacto de descarga puntual.
CREATE TABLE IF NOT EXISTS video_tags (
    video_id TEXT NOT NULL,
    tag_id INTEGER NOT NULL,
    PRIMARY KEY (video_id, tag_id),
    FOREIGN KEY (tag_id) REFERENCES tags(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_video_tags_video ON video_tags(video_id);
