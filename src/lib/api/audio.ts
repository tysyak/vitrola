import { invoke } from '@tauri-apps/api/core'
import type { PlaybackState } from '../types'

export const playTrack = (path: string) => invoke<void>('play_track', { path })
export const pausePlayback = () => invoke<void>('pause_playback')
export const resumePlayback = () => invoke<void>('resume_playback')
export const stopPlayback = () => invoke<void>('stop_playback')
export const getPlaybackState = () => invoke<PlaybackState>('get_playback_state')
export const getAudioSpectrum = () => invoke<number[]>('get_audio_spectrum')
