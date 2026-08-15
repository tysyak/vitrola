import { writable } from 'svelte/store'
import type { AlbumSummary, ArtistSummary, PlaylistSummary } from '../types'

export type ViewName =
  | 'library'
  | 'albums'
  | 'album-detail'
  | 'artists'
  | 'artist-detail'
  | 'devices'
  | 'queue'
  | 'youtube'
  | 'playlists'
  | 'playlist-detail'
  | 'mpd'
  | 'settings'

export const currentView = writable<ViewName>('library')

/**
 * Tarjeta de la grilla que abrió el detalle actual: se guarda el resumen
 * completo (no solo el id) para que el header del detalle pueda pintar
 * título/artista/carátula de inmediato, sin esperar a que llegue la lista
 * de pistas ni depender de qué artista resulte "principal" en la primera
 * fila (una pista puede tener varios artistas vía `track_artists`).
 */
export const selectedAlbum = writable<AlbumSummary | null>(null)
export const selectedArtist = writable<ArtistSummary | null>(null)
export const selectedPlaylist = writable<PlaylistSummary | null>(null)

export function openAlbum(album: AlbumSummary) {
  selectedAlbum.set(album)
  currentView.set('album-detail')
}

export function openArtist(artist: ArtistSummary) {
  selectedArtist.set(artist)
  currentView.set('artist-detail')
}

export function openPlaylist(playlist: PlaylistSummary) {
  selectedPlaylist.set(playlist)
  currentView.set('playlist-detail')
}
