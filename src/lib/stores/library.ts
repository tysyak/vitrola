import { writable } from 'svelte/store'
import type { Album, Artist, Track } from '../types'

export const tracks = writable<Track[]>([])
export const albums = writable<Album[]>([])
export const artists = writable<Artist[]>([])
