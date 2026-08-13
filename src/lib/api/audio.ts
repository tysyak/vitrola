import { invoke } from '@tauri-apps/api/core'
import type { OutputDeviceInfo, PlaybackState, Track } from '../types'

/**
 * `track_id`/`title`/`artist`/... viajan aparte de `path`: el motor de
 * audio no conoce la base de datos, son puramente informativos para el
 * servicio MPRIS (título/artista/álbum/carátula en el widget de medios
 * del escritorio).
 */
export const playTrack = (track: Track) =>
  invoke<void>('play_track', {
    path: track.file_path,
    trackId: track.id,
    title: track.title,
    artist: track.artist_name,
    album: track.album_title,
    artPath: track.cover_art_path,
    durationSeconds: track.duration_seconds ?? undefined,
  })

export const pausePlayback = () => invoke<void>('pause_playback')
export const resumePlayback = () => invoke<void>('resume_playback')
export const stopPlayback = () => invoke<void>('stop_playback')
export const seekPlayback = (seconds: number) => invoke<void>('seek_playback', { seconds })
export const getPlaybackState = () => invoke<PlaybackState>('get_playback_state')
export const getPlaybackPosition = () => invoke<number>('get_playback_position')
export const getPlaybackDuration = () => invoke<number | null>('get_playback_duration')
export const getVolume = () => invoke<number>('get_volume')
export const setVolume = (volume: number) => invoke<void>('set_volume', { volume })
export const getAudioSpectrum = () => invoke<number[]>('get_audio_spectrum')

export const getOutputDevices = () => invoke<OutputDeviceInfo[]>('get_output_devices')
export const getOutputDevice = () => invoke<string | null>('get_output_device')
/** `deviceId: null` vuelve al default del sistema. */
export const setOutputDevice = (deviceId: string | null) =>
  invoke<void>('set_output_device', { deviceId })
