import { invoke } from '@tauri-apps/api/core'
import type { UsbDeviceInfo } from '../types'

export const listUsbDevices = () => invoke<UsbDeviceInfo[]>('list_usb_devices')
export const generateUdevRule = (vendorId: number, productId: number) =>
  invoke<string>('generate_udev_rule', { vendorId, productId })
