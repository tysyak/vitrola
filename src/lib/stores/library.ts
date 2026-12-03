import { listen } from '@tauri-apps/api/event'
import { writable } from 'svelte/store'
import { getTracks, importLibrary, rescanLibrary } from '../api/importer'
import { errorKeyFrom } from '../errorMap'
import type { AlbumSummary, ArtistSummary, Track } from '../types'
import { finishBackgroundTask, startBackgroundTask, updateBackgroundTask } from './backgroundTasks'

export const tracks = writable<Track[]>([])
export const albums = writable<AlbumSummary[]>([])
export const artists = writable<ArtistSummary[]>([])

/** Última key i18n de error de importación, o `null` si la última corrida (si hubo alguna) salió bien. */
export const libraryImportError = writable<string | null>(null)

const IMPORT_TASK_ID = 'library-import'

interface ScanProgress {
  scanned: number
  total: number
  current_file: string
}

/**
 * Dispara la importación y la registra como [`BackgroundTask`] en vez de
 * guardar su progreso en el estado local de `Library.svelte` — así sigue
 * visible (y no se puede relanzar por accidente) sin importar a qué vista
 * se navegue mientras el escaneo sigue corriendo en el backend.
 */
export function importLibraryInBackground(rootPath: string): Promise<void> {
  return runImportInBackground(() => importLibrary(rootPath))
}

/** "Escanear biblioteca": reescanea las carpetas ya importadas sin pedir ninguna. */
export function rescanLibraryInBackground(): Promise<void> {
  return runImportInBackground(rescanLibrary)
}

async function runImportInBackground(run: () => Promise<number>): Promise<void> {
  libraryImportError.set(null)
  startBackgroundTask({ id: IMPORT_TASK_ID, labelKey: 'library.scanning', progress: null })

  // Escuchar el progreso ANTES de que la importación pueda emitir su primer
  // evento no depende de ninguna vista montada: este listener vive tanto
  // como dure la propia llamada, no el componente que la disparó.
  const unlisten = await listen<ScanProgress>('vitrola://import-progress', (event) => {
    const { scanned, total, current_file } = event.payload
    updateBackgroundTask(IMPORT_TASK_ID, {
      labelKey: 'library.scan_progress',
      labelValues: { file: current_file, scanned, total },
      progress: total > 0 ? { current: scanned, total } : null,
    })
  })

  try {
    await run()
    tracks.set(await getTracks())
  } catch (err) {
    libraryImportError.set(errorKeyFrom(err))
  } finally {
    unlisten()
    finishBackgroundTask(IMPORT_TASK_ID)
  }
}
