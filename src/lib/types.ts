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
}

export type SyncAction = 'UpToDate' | 'NeedsSync'

export interface SyncPlanEntry {
  track_id: number
  action: SyncAction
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
