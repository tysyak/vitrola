import { writable } from 'svelte/store'
import { getTheme, setTheme as persistTheme } from '../api/settings'

export type ThemeName = 'dark' | 'light'

export const theme = writable<ThemeName>('dark')

function apply(value: ThemeName) {
  theme.set(value)
  document.documentElement.dataset.theme = value
}

/** Llamado una vez al arrancar: el tema persistido en SQLite manda. */
export async function initTheme() {
  const value = await getTheme()
  apply(value === 'light' ? 'light' : 'dark')
}

export function setTheme(value: ThemeName) {
  apply(value)
  persistTheme(value).catch(() => {
    // Si falla la persistencia, el tema sigue aplicado en esta sesión;
    // se reintentará leer el último valor guardado en el próximo arranque.
  })
}
