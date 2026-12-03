import { invoke } from '@tauri-apps/api/core'
import type { AdbDeviceSummary, AdoptSummary, Device, MtpDeviceSummary, RemoteFileSummary, SyncPlanEntry } from '../types'

export const listSyncTargets = () => invoke<Device[]>('list_sync_targets')
export const previewSyncPlan = (deviceId: number) =>
  invoke<SyncPlanEntry[]>('preview_sync_plan', { deviceId })
export const syncDevice = (deviceId: number) => invoke<void>('sync_device', { deviceId })

export const listMtpDevices = () => invoke<MtpDeviceSummary[]>('list_mtp_devices')
export const listAdbDevices = () => invoke<AdbDeviceSummary[]>('list_adb_devices')

/** Registra por MTP (`index` de `listMtpDevices`) o por ADB (`vendorId`/`productId`
 * de `listAdbDevices`) — genera el marcador de identidad (module 2) que
 * permite reconocer el mismo teléfono sin importar el transporte. */
export const registerSyncDevice = (
  transport: 'mtp' | 'adb',
  ids: { index?: number; vendorId?: number; productId?: number },
  alias: string,
  targetDir: string,
) =>
  invoke<Device>('register_sync_device', {
    transport,
    index: ids.index ?? null,
    vendorId: ids.vendorId ?? null,
    productId: ids.productId ?? null,
    alias,
    targetDir,
  })
/** Si el teléfono recién detectado ya lleva el marcador de un dispositivo
 * registrado, devuelve ese registro (el mismo teléfono reporta seriales
 * distintos por MTP y por ADB, así que el serial no sirve para esto). */
export const identifyDetectedDevice = (
  transport: 'mtp' | 'adb',
  ids: { index?: number; vendorId?: number; productId?: number },
) =>
  invoke<Device | null>('identify_detected_device', {
    transport,
    index: ids.index ?? null,
    vendorId: ids.vendorId ?? null,
    productId: ids.productId ?? null,
  })
export const unregisterSyncDevice = (deviceId: number) => invoke<void>('unregister_sync_device', { deviceId })

/** Perfil de conversión (module 3): calidad solo descendente, nunca ascendente. */
export const updateDeviceTranscodeProfile = (
  deviceId: number,
  transcodeEnabled: boolean,
  targetFormat: string | null,
  targetBitrate: number | null,
) =>
  invoke<Device>('update_device_transcode_profile', {
    deviceId,
    transcodeEnabled,
    targetFormat,
    targetBitrate,
  })

/** Subcarpetas directas de `path` (vacío = raíz) en el dispositivo `index`. */
export const listMtpFolders = (index: number, path: string[]) =>
  invoke<string[]>('list_mtp_folders', { index, path })
/** Crea `name` dentro de `path` y devuelve la lista de subcarpetas resultante. */
export const createMtpFolder = (index: number, path: string[], name: string) =>
  invoke<string[]>('create_mtp_folder', { index, path, name })

/** Análogos a `listMtpFolders`/`createMtpFolder`, para el dispositivo ADB `(vendorId, productId)`. */
export const listAdbFolders = (vendorId: number, productId: number, path: string[]) =>
  invoke<string[]>('list_adb_folders', { vendorId, productId, path })
export const createAdbFolder = (vendorId: number, productId: number, path: string[], name: string) =>
  invoke<string[]>('create_adb_folder', { vendorId, productId, path, name })

/** Para un dispositivo YA registrado: usa el transporte disponible en ese
 * momento (ADB o MTP), sin depender de con cuál se registró — a diferencia
 * de `listMtpFolders`/`listAdbFolders`, que exploran un dispositivo recién
 * detectado y todavía sin registrar. */
export const listDeviceFolders = (deviceId: number, path: string[]) =>
  invoke<string[]>('list_device_folders', { deviceId, path })
export const createDeviceFolder = (deviceId: number, path: string[], name: string) =>
  invoke<string[]>('create_device_folder', { deviceId, path, name })

/** Recorre `scanPath` en el teléfono y marca como ya sincronizada la música que coincide por nombre+tamaño. */
export const adoptExistingFiles = (deviceId: number, scanPath: string[]) =>
  invoke<AdoptSummary>('adopt_existing_files', { deviceId, scanPath })

/** Últimos huérfanos conocidos (caché local, sin tocar el teléfono) o `null` si nunca se escaneó. */
export const getCachedDeviceScan = (deviceId: number) =>
  invoke<RemoteFileSummary[] | null>('get_cached_device_scan', { deviceId })
