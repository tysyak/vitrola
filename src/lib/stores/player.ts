import { listen } from '@tauri-apps/api/event'
import { get, writable } from 'svelte/store'
import {
  getAudioSpectrum,
  getPlaybackDuration,
  getPlaybackPosition,
  getPlaybackState,
  getVolume,
  pausePlayback,
  playTrack as apiPlayTrack,
  resumePlayback,
  seekPlayback,
  setVolume as apiSetVolume,
  stopPlayback,
} from '../api/audio'
import { mpdPause } from '../api/mpd'
import type { PlaybackState, Track } from '../types'
import { mpdStatus } from './mpd'
import * as queueStore from './queue'

export const currentTrack = writable<Track | null>(null)
export const playbackState = writable<PlaybackState>('Stopped')
export const spectrum = writable<number[]>([])
export const position = writable<number>(0)
export const volume = writable<number>(1)

// Carga el volumen persistido de la sesión anterior (module 11:
// `app_settings`, restaurado por el backend al arrancar) para que el
// slider no arranque siempre en 100% aunque el usuario lo haya bajado la
// última vez que usó la app.
getVolume()
  .then((v) => volume.set(v))
  .catch(() => {})

export async function setVolume(v: number) {
  const clamped = Math.min(1, Math.max(0, v))
  volume.set(clamped)
  await apiSetVolume(clamped)
}

let rafHandle: number | null = null
// Distingue "el backend reportó Stopped porque la pista terminó sola" (hay
// que auto-avanzar a la siguiente de la cola) de "el usuario le dio a
// Detener" (no hay que avanzar nada).
let manualStop = false

function stopPolling() {
  if (rafHandle !== null) {
    cancelAnimationFrame(rafHandle)
    rafHandle = null
  }
}

/**
 * El backend no empuja el estado de reproducción por eventos (module 5):
 * redibujar un `<canvas>`/barra de progreso a 60fps encaja mejor con
 * `requestAnimationFrame` sondeando que con IPC push. Se sondea mientras
 * haya una pista cargada y se corta sola al llegar a `Stopped` — momento
 * en el que, si no fue un stop() explícito, se avanza sola a la
 * siguiente pista de la cola (si hay).
 */
function startPolling() {
  if (rafHandle !== null) return

  // `play()` es fire-and-forget: cuando arranca el sondeo, el backend
  // puede seguir reportando el `Stopped` inicial (todavía no procesó el
  // comando Play) durante uno o varios frames. Sin esta bandera, ese
  // primer "Stopped" se confundiría con "la pista ya terminó" y borraría
  // currentTrack/avanzaría la cola antes de que la pista llegara a sonar
  // — solo se trata un `Stopped` como fin real después de haber visto al
  // menos un estado distinto de `Stopped` (Loading/Playing/Paused).
  let sawNonStopped = false

  const tick = async () => {
    try {
      const [state, bars, pos, duration] = await Promise.all([
        getPlaybackState(),
        getAudioSpectrum(),
        getPlaybackPosition(),
        getPlaybackDuration(),
      ])
      playbackState.set(state)
      spectrum.set(bars)
      position.set(pos)

      // La duración que trae la biblioteca importada (`lofty`, module 8)
      // puede faltar o ser 0 en algunos archivos VBR sin cabecera
      // Xing/VBRI válida; la que reporta el propio decodificador una vez
      // abrió el contenedor es más confiable y la reemplaza aquí — así la
      // barra de progreso no se queda "pegada" al final por un max
      // incorrecto (ver stores/player.ts / TopBar.svelte: max cae a 1
      // cuando duration_seconds es 0/null).
      if (duration !== null) {
        currentTrack.update((track) =>
          track && track.duration_seconds !== duration ? { ...track, duration_seconds: duration } : track,
        )
      }

      if (state !== 'Stopped') {
        sawNonStopped = true
      } else if (sawNonStopped) {
        stopPolling()
        const wasManual = manualStop
        manualStop = false
        if (!wasManual) {
          const next = queueStore.advanceIndex()
          if (next) {
            void playInternal(next)
            return
          }
        }
        currentTrack.set(null)
        position.set(0)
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

/**
 * Exclusión mutua con MPD (module MPD): no tiene sentido que suenen los
 * dos a la vez. Pausa (no detiene del todo) MPD antes de arrancar o
 * reanudar la reproducción local.
 */
async function pauseMpdIfPlaying() {
  if (get(mpdStatus)?.state === 'Play') {
    await mpdPause().catch(() => {})
  }
}

async function playInternal(track: Track) {
  await pauseMpdIfPlaying()
  currentTrack.set(track)
  // El backend decodifica en streaming (arranca casi al instante), pero
  // abrir+sondear el contenedor sigue tomando un instante — este estado
  // intermedio evita que la UI parezca no haber reaccionado al click.
  playbackState.set('Loading')
  position.set(0)
  startPolling()
  await apiPlayTrack(track)
}

/** Reemplaza la cola por `tracks` y arranca en `startIndex`. */
export async function playFromQueue(tracks: Track[], startIndex: number) {
  queueStore.setQueue(tracks, startIndex)
  const track = tracks[startIndex]
  if (track) await playInternal(track)
}

export async function playNext() {
  const next = queueStore.advanceIndex()
  if (next) await playInternal(next)
}

export async function playPrevious() {
  const previous = queueStore.retreatIndex()
  if (previous) await playInternal(previous)
}

/** Salta directamente a `index` dentro de la cola actual y reproduce. */
export async function playQueueIndex(index: number) {
  const track = queueStore.jumpTo(index)
  if (track) await playInternal(track)
}

export async function togglePause() {
  const state = get(playbackState)
  if (state === 'Playing') {
    await pausePlayback()
    playbackState.set('Paused')
  } else if (state === 'Paused') {
    await pauseMpdIfPlaying()
    await resumePlayback()
    playbackState.set('Playing')
  }
}

export async function seekTo(seconds: number) {
  position.set(seconds)
  await seekPlayback(seconds)
}

export async function stopTrack() {
  manualStop = true
  await stopPlayback()
  playbackState.set('Stopped')
  spectrum.set([])
  position.set(0)
  currentTrack.set(null)
  stopPolling()
}

/**
 * Siguiente/Anterior de MPRIS (teclas multimedia, widget de medios del
 * escritorio, playerctl) no pueden resolverse en el backend: la cola de
 * reproducción vive en el frontend. El backend reenvía la pulsación como
 * este evento; aquí se despacha a la misma lógica que usan los botones
 * de la propia UI.
 */
listen<string>('vitrola://mpris-command', (event) => {
  if (event.payload === 'next') {
    void playNext()
  } else if (event.payload === 'previous') {
    void playPrevious()
  }
}).catch(() => {
  // Backend no disponible (p. ej. `vite` suelto sin Tauri): no hay MPRIS
  // que escuchar en ese caso.
})
