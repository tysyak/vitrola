import { writable } from 'svelte/store'

export type ViewName = 'library' | 'devices' | 'settings'

export const currentView = writable<ViewName>('library')
