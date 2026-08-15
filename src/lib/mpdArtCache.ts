import { getMpdAlbumSongs, getMpdArt, getMpdArtistSongs } from './api/mpd'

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

/**
 * Carátula "representativa" de un álbum/artista de MPD, para las grillas
 * de `MpdAlbumsTab`/`MpdArtistsTab`: se usa la del primer archivo que
 * devuelva MPD para ese álbum/artista, igual que la biblioteca local, que
 * fija la carátula del álbum con la primera pista importada y nunca la
 * cambia por otra pista posterior (ver `set_album_cover_if_missing` en
 * `db::queries`). Acá el "primero que se encuentra, se queda" se logra
 * cacheando por título/nombre — una vez resuelto, no se vuelve a pedir.
 */
const albumSampleUriCache = new Map<string, Promise<string | null>>()
const artistSampleUriCache = new Map<string, Promise<string | null>>()

export function resolveMpdAlbumArt(title: string): Promise<string | null> {
  let pending = albumSampleUriCache.get(title)
  if (!pending) {
    pending = getMpdAlbumSongs(title)
      .then((songs) => songs[0]?.file ?? null)
      .catch(() => null)
    albumSampleUriCache.set(title, pending)
  }
  return pending
}

export function resolveMpdArtistArt(name: string): Promise<string | null> {
  let pending = artistSampleUriCache.get(name)
  if (!pending) {
    pending = getMpdArtistSongs(name)
      .then((songs) => songs[0]?.file ?? null)
      .catch(() => null)
    artistSampleUriCache.set(name, pending)
  }
  return pending
}
