import { derived, get, writable } from 'svelte/store'
import type { Track } from '../types'

export const queue = writable<Track[]>([])
export const queueIndex = writable<number>(-1)
export const showQueue = writable<boolean>(false)

export const currentQueueTrack = derived(
  [queue, queueIndex],
  ([$queue, $queueIndex]) => ($queueIndex >= 0 && $queueIndex < $queue.length ? $queue[$queueIndex] : null),
)

// Derivados (no las funciones hasNext/hasPrevious de abajo) para uso en
// plantillas Svelte: solo suscribiéndose a un store con `$` se vuelve a
// evaluar cuando cambia; una función que internamente hace get() no.
export const hasNextTrack = derived([queue, queueIndex], ([$queue, $queueIndex]) => $queueIndex + 1 < $queue.length)
export const hasPreviousTrack = derived([queue, queueIndex], ([, $queueIndex]) => $queueIndex > 0)

/** Reemplaza la cola entera y selecciona `startIndex` (sin reproducir). */
export function setQueue(tracks: Track[], startIndex = 0) {
  queue.set(tracks)
  queueIndex.set(tracks.length > 0 ? startIndex : -1)
}

export function addToQueue(track: Track) {
  queue.update((q) => [...q, track])
  // Si la cola estaba vacía, la nueva pista pasa a ser la actual (sin
  // arrancar reproducción sola — eso lo decide quien llame a play()).
  if (get(queueIndex) === -1) {
    queueIndex.set(0)
  }
}

export function removeFromQueue(index: number) {
  const current = get(queueIndex)
  queue.update((q) => q.filter((_, i) => i !== index))
  if (index < current) {
    queueIndex.set(current - 1)
  } else if (index === current) {
    // Se quitó la pista actual: el índice apunta ahora a lo que la
    // sucedía (mismo número, la lista se acortó un puesto).
    queueIndex.update((i) => Math.min(i, get(queue).length - 1))
  }
}

export function clearQueue() {
  queue.set([])
  queueIndex.set(-1)
}

/** Avanza el índice y devuelve la pista siguiente, o `null` si no hay. */
export function advanceIndex(): Track | null {
  const q = get(queue)
  const i = get(queueIndex)
  if (i + 1 < q.length) {
    queueIndex.set(i + 1)
    return q[i + 1]
  }
  return null
}

export function retreatIndex(): Track | null {
  const q = get(queue)
  const i = get(queueIndex)
  if (i > 0) {
    queueIndex.set(i - 1)
    return q[i - 1]
  }
  return null
}

export function jumpTo(index: number): Track | null {
  const q = get(queue)
  if (index >= 0 && index < q.length) {
    queueIndex.set(index)
    return q[index]
  }
  return null
}

export function hasNext(): boolean {
  return get(queueIndex) + 1 < get(queue).length
}

export function hasPrevious(): boolean {
  return get(queueIndex) > 0
}
