import { writable } from 'svelte/store'

/**
 * Tarea de larga duración corriendo en el backend (importar biblioteca,
 * descargar de YouTube, a futuro sincronizar/copiar a un dispositivo). Vive
 * en un store global — no en el estado local de la vista que la disparó —
 * para que navegar a otra sección no la "pierda": ni el backend deja de
 * trabajar (nunca dependió del frontend para seguir corriendo), ni la UI
 * deja de mostrar que está en curso.
 */
export interface BackgroundTask {
  id: string
  /** Clave i18n de la etiqueta; nunca texto ya resuelto (normativa i18n). */
  labelKey: string
  labelValues?: Record<string, string | number>
  /** `null` = sin progreso medible todavía (spinner indeterminado). */
  progress: { current: number; total: number } | null
}

export const backgroundTasks = writable<BackgroundTask[]>([])

/** Reemplaza cualquier tarea previa con el mismo `id` (relanzar no duplica). */
export function startBackgroundTask(task: BackgroundTask) {
  backgroundTasks.update((tasks) => [...tasks.filter((t) => t.id !== task.id), task])
}

export function updateBackgroundTask(id: string, patch: Partial<Omit<BackgroundTask, 'id'>>) {
  backgroundTasks.update((tasks) => tasks.map((t) => (t.id === id ? { ...t, ...patch } : t)))
}

/** No hace nada si la tarea ya no está (terminó, o nunca se llegó a registrar). */
export function finishBackgroundTask(id: string) {
  backgroundTasks.update((tasks) => tasks.filter((t) => t.id !== id))
}
