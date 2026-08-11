import { invoke } from '@tauri-apps/api/core'

export const getLocale = () => invoke<string>('get_locale')
export const setLocale = (locale: string) => invoke<void>('set_locale', { locale })
export const getTheme = () => invoke<string>('get_theme')
export const setTheme = (theme: string) => invoke<void>('set_theme', { theme })
