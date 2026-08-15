import { invoke } from '@tauri-apps/api/core'
import type { MpdAlbumSummary, MpdArtistSummary, MpdConfig, MpdConnectionState, MpdSong, MpdStatus } from '../types'

export const getMpdConfig = () => invoke<MpdConfig>('get_mpd_config')
/** Conecta con la config guardada (si hay) la primera vez que se entra a esta sección. Idempotente. */
export const ensureMpdConnected = () => invoke<void>('ensure_mpd_connected')
/** `password: null` no toca la guardada; `''` la borra; cualquier otro valor la reemplaza. */
export const setMpdConfig = (host: string, port: number, password: string | null) =>
  invoke<void>('set_mpd_config', { host, port, password })
export const disconnectMpd = () => invoke<void>('disconnect_mpd')
export const getMpdConnectionState = () => invoke<MpdConnectionState>('get_mpd_connection_state')

export const getMpdStatus = () => invoke<MpdStatus>('get_mpd_status')
export const getMpdCurrentSong = () => invoke<MpdSong | null>('get_mpd_current_song')
export const getMpdQueue = () => invoke<MpdSong[]>('get_mpd_queue')

export const mpdPlay = () => invoke<void>('mpd_play')
export const mpdPlayId = (songId: number) => invoke<void>('mpd_play_id', { songId })
export const mpdPause = () => invoke<void>('mpd_pause')
export const mpdResume = () => invoke<void>('mpd_resume')
export const mpdStop = () => invoke<void>('mpd_stop')
export const mpdNext = () => invoke<void>('mpd_next')
export const mpdPrevious = () => invoke<void>('mpd_previous')
export const mpdSeek = (seconds: number) => invoke<void>('mpd_seek', { seconds })
export const mpdSetVolume = (volume: number) => invoke<void>('mpd_set_volume', { volume })
export const mpdSetRandom = (enabled: boolean) => invoke<void>('mpd_set_random', { enabled })
export const mpdSetRepeat = (enabled: boolean) => invoke<void>('mpd_set_repeat', { enabled })
export const mpdSearch = (query: string) => invoke<MpdSong[]>('mpd_search', { query })
export const mpdAddToQueue = (uri: string) => invoke<number>('mpd_add_to_queue', { uri })
export const mpdRemoveFromQueue = (songId: number) => invoke<void>('mpd_remove_from_queue', { songId })
export const mpdClearQueue = () => invoke<void>('mpd_clear_queue')
/** Agrega toda la biblioteca a la cola en un solo comando (equivalente a `mpc listall | mpc add`). */
export const mpdAddAll = () => invoke<void>('mpd_add_all')
export const mpdShuffle = () => invoke<void>('mpd_shuffle')

/** Carátula embebida o de carpeta para `uri` (ver `mpd::art`), ya cacheada en disco. */
export const getMpdArt = (uri: string) => invoke<string | null>('get_mpd_art', { uri })

export const getMpdAlbums = () => invoke<MpdAlbumSummary[]>('get_mpd_albums')
export const getMpdArtists = () => invoke<MpdArtistSummary[]>('get_mpd_artists')
export const getMpdAlbumSongs = (album: string) => invoke<MpdSong[]>('get_mpd_album_songs', { album })
export const getMpdArtistSongs = (artist: string) => invoke<MpdSong[]>('get_mpd_artist_songs', { artist })
