import { invoke } from '@tauri-apps/api/core'
import type { Playlist, PlaylistItemTrack, PlaylistSummary, Track, TrackOrigin } from '../types'

export const createPlaylist = (name: string, tags: string[]) =>
  invoke<number>('create_playlist', { name, tags })

export const getPlaylists = () => invoke<PlaylistSummary[]>('get_playlists')
export const getPlaylist = (playlistId: number) => invoke<Playlist | null>('get_playlist', { playlistId })
export const getPlaylistTracks = (playlistId: number) =>
  invoke<Track[]>('get_playlist_tracks', { playlistId })
export const getPlaylistItems = (playlistId: number) =>
  invoke<PlaylistItemTrack[]>('get_playlist_items', { playlistId })

export const addTrackToPlaylist = (playlistId: number, source: TrackOrigin, sourceTrackId: number) =>
  invoke<number>('add_track_to_playlist', { playlistId, source, sourceTrackId })

export const removePlaylistItem = (itemId: number) => invoke<void>('remove_playlist_item', { itemId })

export const reorderPlaylistItems = (orderedItemIds: number[]) =>
  invoke<void>('reorder_playlist_items', { orderedItemIds })

export const setPlaylistTags = (playlistId: number, tags: string[]) =>
  invoke<void>('set_playlist_tags', { playlistId, tags })

export const deletePlaylist = (playlistId: number) => invoke<void>('delete_playlist', { playlistId })
