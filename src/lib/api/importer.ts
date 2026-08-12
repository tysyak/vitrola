import { invoke } from '@tauri-apps/api/core'
import type { AlbumSummary, ArtistSummary, Track } from '../types'

export const importLibrary = (rootPath: string) => invoke<number>('import_library', { rootPath })
export const getTracks = () => invoke<Track[]>('get_tracks')
export const getAlbums = () => invoke<AlbumSummary[]>('get_albums')
export const getArtists = () => invoke<ArtistSummary[]>('get_artists')
export const getTracksByAlbum = (title: string) => invoke<Track[]>('get_tracks_by_album', { title })
export const getTracksByArtist = (artistId: number) =>
  invoke<Track[]>('get_tracks_by_artist', { artistId })
