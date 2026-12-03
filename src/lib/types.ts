export interface Artist {
  id: number
  name: string
}

export interface Album {
  id: number
  title: string
  artist_id: number | null
  release_year: number | null
  cover_art_path: string | null
}

/**
 * Forma que devuelve `get_albums` (ver db::queries::list_albums_with_details).
 * Agrupada por título, no por id: un álbum compilatorio con varios
 * artistas principales entre sus pistas aparece como una sola tarjeta con
 * todos ellos en `artist_names`.
 */
export interface AlbumSummary {
  title: string
  artist_names: string[]
  cover_art_path: string | null
  track_count: number
}

/** Forma que devuelve `get_artists` (ver db::queries::list_artists_with_details). */
export interface ArtistSummary {
  id: number
  name: string
  album_count: number
  track_count: number
  cover_art_path: string | null
}

/**
 * `tracks.id` (biblioteca local) y `youtube_tracks.id` (module YouTube) son
 * autoincrementales independientes: un id=5 local y un id=5 de YouTube
 * coexisten. Cualquier comparación de "¿es esta la pista sonando/en esta
 * fila?" debe usar `(id, origin)`, nunca solo `id`.
 */
export type TrackOrigin = 'local' | 'youtube'

export interface Track {
  id: number
  file_path: string
  file_hash: string
  format: string
  title: string
  album_id: number | null
  genre_id: number | null
  track_number: number | null
  duration_seconds: number | null
  /** Resueltos vía JOIN en el backend (ver db::queries::list_tracks). */
  artist_name: string | null
  album_title: string | null
  cover_art_path: string | null
  origin: TrackOrigin
  /** `video_id` de YouTube para pistas de ese origen; `null` en pistas locales. */
  video_id: string | null
}

export interface Device {
  id: number
  hw_id: string
  alias: string
  sync_mode: string
  target_dir: string
  transcode_enabled: boolean
  target_format: string | null
  target_bitrate: number | null
  /** Marcador de identidad (module 2) — permite reconocer el mismo teléfono sin importar el transporte. */
  marker_id: string | null
  /** Solo para dispositivos registrados por ADB — permite descartarlo de "detectados sin registrar". */
  adb_vendor_id: number | null
  adb_product_id: number | null
}

export type SyncAction = 'UpToDate' | 'NeedsSync'

export interface SyncPlanEntry {
  track_id: number
  action: SyncAction
  title: string
  artist_name: string | null
}

/** Dispositivo visto por `libmtp` — enumeración aparte de `UsbDeviceInfo` (`rusb`). */
export interface MtpDeviceSummary {
  index: number
  friendly_name: string
  hw_id: string | null
  vendor_id: number
  product_id: number
}

/** Dispositivo visto por `adb_client` — vendor_id/product_id en vez de índice. */
export interface AdbDeviceSummary {
  vendor_id: number
  product_id: number
  description: string
}

export interface SyncProgress {
  synced: number
  total: number
  current_file: string
}

export interface SyncSummary {
  synced: number
  failed: number
}

export interface RemoteFileSummary {
  name: string
  path: string
}

export interface AdoptSummary {
  adopted: number
  orphans: RemoteFileSummary[]
}

export interface ScanProgress {
  folders_scanned: number
  files_found: number
}

export interface UsbDeviceInfo {
  vendor_id: number
  product_id: number
  bus_number: number
  address: number
}

export interface PathsConfig {
  download_base_path: string
  path_binary_ffmpeg: string
  path_binary_ytdlp: string
  /** `null` = usa la caché del sistema (ver youtube::cache). */
  youtube_download_path: string | null
}

export interface TemplatesConfig {
  format_album: string
  format_track: string
  format_playlist: string
  format_mix: string
}

export interface DelimitersConfig {
  filename_delimiter_artist: string
  filename_delimiter_album_artist: string
}

export interface AppConfig {
  paths: PathsConfig
  templates: TemplatesConfig
  delimiters: DelimitersConfig
}

export type PlaybackState = 'Stopped' | 'Loading' | 'Playing' | 'Paused'

/** `id` es el identificador estable de `cpal` (ver audio::output::OutputDeviceInfo). */
export interface OutputDeviceInfo {
  id: string
  name: string
}

export interface MusicBrainzRecording {
  id: string
  title: string
  artist_credit: { name: string }[]
}

/** Forma de AppError tal como cruza el IPC (ver error.rs). */
export interface AppErrorPayload {
  code: string
  message: string
}

export type DownloadMode = 'audio' | 'video'

/** Forma de YoutubeVideoInfo (ver youtube::probe). */
export interface YoutubeVideoInfo {
  video_id: string
  title: string
  uploader: string | null
  duration_seconds: number | null
  thumbnail_url: string | null
  /** Vacío para entradas de una lista (yt-dlp las resuelve "flat"). */
  tags: string[]
}

/** Forma de YoutubeProbeResult (ver youtube::probe): distingue video suelto de lista. */
export type YoutubeProbeResult =
  | ({ kind: 'video' } & YoutubeVideoInfo)
  | { kind: 'playlist'; title: string; entries: YoutubeVideoInfo[] }

export interface Playlist {
  id: number
  name: string
  tags: string[]
}

/** Forma que devuelve `get_playlists` (ver db::queries::list_playlists). */
export interface PlaylistSummary {
  id: number
  name: string
  tags: string[]
  item_count: number
}

/**
 * Una fila de la playlist ya resuelta a su `Track` real, con el id de la
 * fila (`item_id`) aparte del id de la pista referenciada — necesario para
 * quitar/reordenar un ítem puntual (ver db::models::PlaylistItemTrack).
 */
export interface PlaylistItemTrack {
  item_id: number
  track: Track
}

/**
 * Panel de control de un servidor MPD externo (ver `src-tauri/src/mpd/`):
 * catálogo/cola completamente aparte del `Track`/reproductor propios de
 * Vitrola, nunca se mezclan entre sí.
 */
export type MpdConnectionState = 'Disconnected' | 'Connecting' | 'Connected'
export type MpdPlayState = 'Play' | 'Pause' | 'Stop'

export interface MpdStatus {
  state: MpdPlayState
  volume: number | null
  repeat: boolean
  random: boolean
  single: boolean
  consume: boolean
  playlist_length: number
  song_id: number | null
  elapsed: number | null
  duration: number | null
  bitrate: number | null
}

/** `id`/`pos` son ausentes en resultados crudos de búsqueda, presentes en la cola. */
export interface MpdSong {
  id: number | null
  pos: number | null
  file: string
  title: string | null
  artist: string | null
  album: string | null
  duration: number | null
  track: string | null
}

/** La contraseña real nunca cruza el IPC — solo si hay una guardada. */
export interface MpdConfig {
  host: string | null
  port: number | null
  has_password: boolean
}

/** MPD no tiene ids de álbum/artista — el nombre es la clave, igual que `AlbumSummary` local. */
export interface MpdAlbumSummary {
  title: string
  artist_names: string[]
  song_count: number
}

export interface MpdArtistSummary {
  name: string
  song_count: number
}
