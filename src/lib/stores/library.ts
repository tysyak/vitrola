import { writable } from 'svelte/store'
import type { AlbumSummary, ArtistSummary, Track } from '../types'

export const tracks = writable<Track[]>([])
export const albums = writable<AlbumSummary[]>([])
export const artists = writable<ArtistSummary[]>([])
