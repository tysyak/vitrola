import { listen } from '@tauri-apps/api/event'
import { get, writable } from 'svelte/store'
import { pausePlayback } from '../api/audio'
import {
  disconnectMpd,
  getMpdConnectionState,
  getMpdCurrentSong,
  getMpdQueue,
  getMpdStatus,
  mpdAddAll,
  mpdAddToQueue,
  mpdClearQueue,
  mpdNext,
  mpdPause,
  mpdPlay,
  mpdPlayId,
  mpdPrevious,
  mpdRemoveFromQueue,
  mpdResume,
  mpdSearch,
  mpdSeek,
  mpdSetRandom,
  mpdSetRepeat,
  mpdSetVolume,
  mpdShuffle,
  mpdStop,
  setMpdConfig,
} from '../api/mpd'
import type { MpdConnectionState, MpdSong, MpdStatus } from '../types'
import { playbackState } from './player'

export const mpdConnectionState = writable<MpdConnectionState>('Disconnected')
export const mpdStatus = writable<MpdStatus | null>(null)
export const mpdCurrentSong = writable<MpdSong | null>(null)
export const mpdQueue = writable<MpdSong[]>([])

listen<MpdConnectionState>('vitrola://mpd-connection-state', (event) => {
  mpdConnectionState.set(event.payload)
}).catch(() => {
  // Backend no disponible (p. ej. `vite` suelto sin Tauri).
})

listen<{ status: MpdStatus; current_song: MpdSong | null }>('vitrola://mpd-status', (event) => {
  mpdStatus.set(event.payload.status)
  mpdCurrentSong.set(event.payload.current_song)
}).catch(() => {})

// Sin payload a propósito (ver `mpd::client::publish_full_snapshot`): es
// solo el aviso de "cambió", la cola real se pide aparte con
// `getMpdQueue()` — una cola de miles de canciones viajando entera como
// payload de este evento (que Tauri termina inyectando como script en el
// WebView) alcanzaba para trabarlo por completo.
listen('vitrola://mpd-queue', () => {
  getMpdQueue()
    .then((queue) => mpdQueue.set(queue))
    .catch(() => {})
}).catch(() => {})

/**
 * El comando `idle` de MPD (ver `mpd::client`) solo empuja cambios
 * discretos — no avisa cada segundo mientras suena algo — así que
 * `elapsed` quedaría congelado entre eventos reales sin este sondeo
 * liviano. Mucho más barato que el `requestAnimationFrame` a 60fps del
 * reproductor local (ahí sí hace falta esa resolución para el espectro);
 * acá alcanza con ~1Hz, y es un no-op barato mientras no hay conexión.
 */
setInterval(() => {
  if (get(mpdConnectionState) !== 'Connected') return
  getMpdStatus()
    .then((status) => mpdStatus.set(status))
    .catch(() => {})
}, 1000)

export async function saveConfig(host: string, port: number, password: string | null) {
  await setMpdConfig(host, port, password)
}

export async function disconnect() {
  await disconnectMpd()
  mpdConnectionState.set('Disconnected')
  mpdStatus.set(null)
  mpdCurrentSong.set(null)
  mpdQueue.set([])
}

/** Snapshot inicial al montar la vista — después, todo llega por push. */
export async function refreshAll() {
  const [state, status, currentSong, queue] = await Promise.all([
    getMpdConnectionState(),
    getMpdStatus().catch(() => null),
    getMpdCurrentSong().catch(() => null),
    getMpdQueue().catch(() => []),
  ])
  mpdConnectionState.set(state)
  if (status) mpdStatus.set(status)
  mpdCurrentSong.set(currentSong)
  mpdQueue.set(queue)
}

/**
 * Exclusión mutua con el reproductor local (module de audio local): no
 * tiene sentido que suenen los dos a la vez. Pausa (no detiene del todo,
 * para poder retomarlo después) el reproductor local antes de arrancar o
 * reanudar MPD.
 */
async function pauseLocalIfPlaying() {
  if (get(playbackState) === 'Playing') {
    await pausePlayback().catch(() => {})
    playbackState.set('Paused')
  }
}

export async function play() {
  await pauseLocalIfPlaying()
  await mpdPlay()
}

export async function playId(songId: number) {
  await pauseLocalIfPlaying()
  await mpdPlayId(songId)
}

export async function togglePause() {
  const status = get(mpdStatus)
  if (status?.state === 'Play') {
    await mpdPause()
  } else {
    await pauseLocalIfPlaying()
    await mpdResume()
  }
}

export async function stop() {
  await mpdStop()
}

export async function next() {
  await mpdNext()
}

export async function previous() {
  await mpdPrevious()
}

export async function seek(seconds: number) {
  await mpdSeek(seconds)
}

export async function setVolume(volume: number) {
  await mpdSetVolume(volume)
}

export async function toggleRandom() {
  const status = get(mpdStatus)
  await mpdSetRandom(!(status?.random ?? false))
}

export async function toggleRepeat() {
  const status = get(mpdStatus)
  await mpdSetRepeat(!(status?.repeat ?? false))
}

export async function search(query: string): Promise<MpdSong[]> {
  return mpdSearch(query)
}

export async function addToQueue(uri: string): Promise<number> {
  return mpdAddToQueue(uri)
}

export async function removeFromQueue(songId: number) {
  await mpdRemoveFromQueue(songId)
}

export async function clearQueue() {
  await mpdClearQueue()
}

/** Vacía la cola, carga toda la biblioteca de MPD y la mezcla — equivalente a `mpc clear; mpc listall | mpc add; mpc shuffle`. */
export async function shuffleLibrary() {
  await mpdClearQueue()
  await mpdAddAll()
  await mpdShuffle()
}
