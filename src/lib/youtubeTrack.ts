import type { Track } from './types'

const VIDEO_EXTENSIONS = new Set(['mp4', 'webm', 'mkv'])

/**
 * Heurística por extensión de archivo: el `Track` aplanado de una pista de
 * YouTube (ver `db::queries::row_to_youtube_track_as_track`) no lleva un
 * campo `mode` explícito a propósito — `Track` es agnóstico al origen más
 * allá de `origin`. Un video descargado queda en un contenedor de video
 * (mp4/webm); uno de solo audio, en uno de audio (m4a/opus/mp3/...).
 */
export function isVideoTrack(track: Track): boolean {
  return track.origin === 'youtube' && VIDEO_EXTENSIONS.has(track.format.toLowerCase())
}
