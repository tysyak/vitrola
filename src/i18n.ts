import { init, register } from 'svelte-i18n'

register('es', () => import('./locales/es.json'))
register('en', () => import('./locales/en.json'))

/**
 * El idioma inicial lo decide el backend (tabla `app_settings`, ver
 * módulo 10/11 del spec) — español por defecto si el backend no está
 * disponible (p. ej. corriendo el frontend suelto con `vite` sin Tauri).
 */
export function setupI18n(initialLocale: string) {
  init({
    fallbackLocale: 'es',
    initialLocale,
  })
}
