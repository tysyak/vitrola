import { get, writable } from 'svelte/store'
import {
  getAudioSpectrum,
  getPlaybackState,
  pausePlayback,
  playTrack as apiPlayTrack,
  resumePlayback,
  stopPlayback,
} from '../api/audio'
import type { PlaybackState, Track } from '../types'

export const currentTrack = writable<Track | null>(null)
export const playbackState = writable<PlaybackState>('Stopped')
export const spectrum = writable<number[]>([])

let rafHandle: number | null = null

function stopPolling() {
  if (rafHandle !== null) {
    cancelAnimationFrame(rafHandle)
    rafHandle = null
  }
}

/**
 * El backend no empuja el estado de reproducción por eventos (module 5):
 * redibujar un `<canvas>` a 60fps encaja mejor con `requestAnimationFrame`
 * sondeando que con IPC push. Se sondea mientras haya una pista cargada
 * (sonando o en pausa) y se corta sola en cuanto el backend reporta
 * `Stopped` — tanto por un stop() explícito como porque la pista terminó
 * sola (ver audio::player::run en Rust).
 */
function startPolling() {
  if (rafHandle !== null) return

  const tick = async () => {
    try {
      const [state, bars] = await Promise.all([getPlaybackState(), getAudioSpectrum()])
      playbackState.set(state)
      spectrum.set(bars)
      if (state === 'Stopped') {
        currentTrack.set(null)
        stopPolling()
        return
      }
    } catch {
      stopPolling()
      return
    }
    rafHandle = requestAnimationFrame(tick)
  }
  rafHandle = requestAnimationFrame(tick)
}

export async function playTrack(track: Track) {
  currentTrack.set(track)
  // El backend decodifica el archivo COMPLETO a memoria antes de poder
  // sonar (module 5); en una pista larga eso puede tardar varios
  // segundos. Sin este estado intermedio no hay ninguna señal visual
  // durante esa espera, lo que invita a reclickear "Reproducir" — y cada
  // click nuevo cancela la decodificación en curso y la reinicia desde
  // cero, así que nunca llega a sonar.
  playbackState.set('Loading')
  startPolling()
  await apiPlayTrack(track.file_path)
}

export async function togglePause() {
  const state = get(playbackState)
  if (state === 'Playing') {
    await pausePlayback()
    playbackState.set('Paused')
  } else if (state === 'Paused') {
    await resumePlayback()
    playbackState.set('Playing')
  }
}

export async function stopTrack() {
  await stopPlayback()
  playbackState.set('Stopped')
  spectrum.set([])
  currentTrack.set(null)
  stopPolling()
}
