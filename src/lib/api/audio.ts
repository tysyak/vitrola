import { invoke } from '@tauri-apps/api/core'
import type { PlaybackState } from '../types'

export const playTrack = (path: string) => invoke<void>('play_track', { path })
export const pausePlayback = () => invoke<void>('pause_playback')
export const resumePlayback = () => invoke<void>('resume_playback')
export const stopPlayback = () => invoke<void>('stop_playback')
export const seekPlayback = (seconds: number) => invoke<void>('seek_playback', { seconds })
export const getPlaybackState = () => invoke<PlaybackState>('get_playback_state')
export const getPlaybackPosition = () => invoke<number>('get_playback_position')
export const getAudioSpectrum = () => invoke<number[]>('get_audio_spectrum')
