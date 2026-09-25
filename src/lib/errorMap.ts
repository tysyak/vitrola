import type { AppErrorPayload } from './types'

/**
 * Traduce los códigos constantes que emite el backend (nunca strings
 * localizados, ver módulo 10) a claves de `src/locales/*.json`. Cubre
 * tanto códigos de error (`AppError.code`, viajan en `Result::Err`) como
 * códigos de estado/evento (`StatusCode`, viajan en eventos Tauri).
 */
const errorMap: Record<string, string> = {
  ERR_MTP_BUSY: 'sync.errors.mtp_busy',
  ERR_DEVICE_LOCKED: 'sync.errors.device_locked',
  ERR_DEVICE_NOT_FOUND: 'sync.errors.device_not_found',
  ERR_SYNC_STORAGE_FULL: 'sync.errors.storage_full',
  ERR_SYNC_MTP_ERROR: 'sync.errors.mtp_error',
  ERR_SYNC_NOT_IMPLEMENTED: 'sync.errors.not_implemented',
  ERR_USB_NOT_IMPLEMENTED: 'sync.errors.not_implemented',
  ERR_TRANSCODE_IO: 'sync.errors.transcode_io',
  ERR_TRANSCODE_FFMPEG_FAILED: 'sync.errors.transcode_failed',
  ERR_TRANSCODE_FFMPEG_NOT_FOUND: 'sync.errors.transcode_ffmpeg_not_found',
  ERR_SYNC_ADB_ERROR: 'sync.errors.adb_error',
  ERR_SYNC_ADB_SERVER_BUSY: 'sync.errors.adb_server_busy',
  ERR_SYNC_REMOTE_PATH_NOT_FOUND: 'sync.errors.remote_path_not_found',
  SYNC_OK: 'sync.status.ok',
  SYNC_NOT_IMPLEMENTED: 'sync.status.not_implemented',
  ERR_YOUTUBE_YTDLP_NOT_FOUND: 'youtube.errors.ytdlp_not_found',
  ERR_YOUTUBE_YTDLP_FAILED: 'youtube.errors.ytdlp_failed',
  ERR_YOUTUBE_PARSE: 'youtube.errors.parse',
  ERR_YOUTUBE_INVALID_URL: 'youtube.errors.invalid_url',
  ERR_YOUTUBE_VIDEO_UNAVAILABLE: 'youtube.errors.video_unavailable',
  ERR_YOUTUBE_TIMEOUT: 'youtube.errors.timeout',
  ERR_PLAYLIST_DUPLICATE_NAME: 'playlists.errors.duplicate_name',
  ERR_PLAYLIST_NOT_FOUND: 'playlists.errors.not_found',
  ERR_MPD_IO: 'mpd.errors.io',
  ERR_MPD_CONNECTION_REFUSED: 'mpd.errors.connection_refused',
  ERR_MPD_NOT_CONNECTED: 'mpd.errors.not_connected',
  ERR_MPD_PROTOCOL: 'mpd.errors.protocol',
  ERR_MPD_AUTH_FAILED: 'mpd.errors.auth_failed',
  ERR_MPD_TIMEOUT: 'mpd.errors.timeout',
}

export function resolveErrorKey(code: string | undefined | null): string {
  if (!code) return 'errors.unknown'
  return errorMap[code] ?? 'errors.unknown'
}

export function isAppErrorPayload(err: unknown): err is AppErrorPayload {
  return (
    typeof err === 'object' &&
    err !== null &&
    typeof (err as Record<string, unknown>).code === 'string' &&
    typeof (err as Record<string, unknown>).message === 'string'
  )
}

/** Extrae una clave i18n de cualquier error atrapado de un invoke() fallido. */
export function errorKeyFrom(err: unknown): string {
  return isAppErrorPayload(err) ? resolveErrorKey(err.code) : 'errors.unknown'
}
