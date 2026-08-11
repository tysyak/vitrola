import { invoke } from '@tauri-apps/api/core'
import type { Device, SyncPlanEntry } from '../types'

export const listSyncTargets = () => invoke<Device[]>('list_sync_targets')
export const previewSyncPlan = (deviceId: number) =>
  invoke<SyncPlanEntry[]>('preview_sync_plan', { deviceId })
export const syncDevice = (deviceId: number) => invoke<void>('sync_device', { deviceId })
