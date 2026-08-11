import { writable } from 'svelte/store'

export type ViewName = 'library' | 'devices' | 'queue' | 'settings'

export const currentView = writable<ViewName>('library')
