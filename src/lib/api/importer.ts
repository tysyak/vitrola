import { invoke } from '@tauri-apps/api/core'
import type { Album, Artist, Track } from '../types'

export const importLibrary = (rootPath: string) => invoke<number>('import_library', { rootPath })
export const getTracks = () => invoke<Track[]>('get_tracks')
export const getAlbums = () => invoke<Album[]>('get_albums')
export const getArtists = () => invoke<Artist[]>('get_artists')
