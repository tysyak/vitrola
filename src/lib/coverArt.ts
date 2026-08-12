import { convertFileSrc } from '@tauri-apps/api/core'

/** `null` cuando no hay carátula, para que el template pueda mostrar un placeholder. */
export function coverArtSrc(path: string | null | undefined): string | null {
  return path ? convertFileSrc(path) : null
}
