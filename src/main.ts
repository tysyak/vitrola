import { mount } from 'svelte'
import { invoke } from '@tauri-apps/api/core'
import { waitLocale } from 'svelte-i18n'
import './app.css'
import { setupI18n } from './i18n'
import { initTheme } from './lib/stores/settings'
import App from './App.svelte'

async function bootstrap() {
  let locale = 'es'
  try {
    locale = await invoke<string>('get_locale')
  } catch {
    // Backend no disponible (p. ej. `vite` suelto sin Tauri): usar default.
  }

  setupI18n(locale)
  await waitLocale()

  try {
    await initTheme()
  } catch {
    // Igual que arriba: sin backend, se queda con el tema oscuro por defecto.
  }

  return mount(App, {
    target: document.getElementById('app')!,
  })
}

export default bootstrap()
