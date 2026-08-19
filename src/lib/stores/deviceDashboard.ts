import { writable } from 'svelte/store'
import type { RemoteFileSummary, ScanProgress, SyncPlanEntry, SyncProgress as TransferProgress } from '../types'

/**
 * Estado del dashboard de cada dispositivo registrado, fuera del
 * componente `Devices.svelte` a propósito: Svelte destruye ese
 * componente al navegar a otra vista (`App.svelte` solo monta la vista
 * activa), así que si este estado viviera en su `<script>` se perdería
 * al volver — mismo criterio que `stores/mpd.ts`/`stores/player.ts`
 * para sus propias vistas.
 */
export interface DeviceDashboardState {
  plan: SyncPlanEntry[] | null
  orphans: RemoteFileSummary[] | null
  showMissing: boolean
  showOrphans: boolean
  syncProgress: TransferProgress | null
  scanProgress: ScanProgress | null
}

function emptyState(): DeviceDashboardState {
  return {
    plan: null,
    orphans: null,
    showMissing: true,
    showOrphans: false,
    syncProgress: null,
    scanProgress: null,
  }
}

export const deviceDashboards = writable<Record<number, DeviceDashboardState>>({})

/** Actualiza (o crea) el estado de `deviceId`, mezclando sobre lo que ya había. */
export function patchDashboard(deviceId: number, patch: Partial<DeviceDashboardState>) {
  deviceDashboards.update((all) => ({
    ...all,
    [deviceId]: { ...(all[deviceId] ?? emptyState()), ...patch },
  }))
}
