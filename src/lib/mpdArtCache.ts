import { getMpdArt } from './api/mpd'

/**
 * Una sola promesa compartida por `uri` para toda la sesión: si la misma
 * canción aparece en la cola, en un resultado de búsqueda y en el detalle
 * de un álbum, solo se pide una vez a Rust (que a su vez ya cachea en
 * disco, ver `mpd::cache`) — evita reinvocar el comando, y por lo tanto
 * abrir una conexión nueva a MPD, para algo ya resuelto o ya en vuelo.
 */
const cache = new Map<string, Promise<string | null>>()

export function resolveMpdArt(uri: string): Promise<string | null> {
  let pending = cache.get(uri)
  if (!pending) {
    pending = getMpdArt(uri).catch(() => null)
    cache.set(uri, pending)
  }
  return pending
}
