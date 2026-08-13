import { writable } from 'svelte/store'
import { getTheme, setTheme as persistTheme } from '../api/settings'

export type ThemeName = 'dark' | 'light' | 'system' | 'ocean'

const THEME_NAMES: ThemeName[] = ['dark', 'light', 'system', 'ocean']

export const theme = writable<ThemeName>('ocean')

function apply(value: ThemeName) {
  theme.set(value)
  if (value === 'system') {
    // Sin `data-theme`, el `@media (prefers-color-scheme)` de app.css
    // manda solo — es lo que ya sigue en vivo el tema del escritorio sin
    // que este módulo tenga que escuchar cambios de sistema por su cuenta.
    delete document.documentElement.dataset.theme
  } else {
    document.documentElement.dataset.theme = value
  }
}

/** Llamado una vez al arrancar: el tema persistido en SQLite manda. */
export async function initTheme() {
  const value = await getTheme()
  apply(THEME_NAMES.includes(value as ThemeName) ? (value as ThemeName) : 'ocean')
}

export function setTheme(value: ThemeName) {
  apply(value)
  persistTheme(value).catch(() => {
    // Si falla la persistencia, el tema sigue aplicado en esta sesión;
    // se reintentará leer el último valor guardado en el próximo arranque.
  })
}
