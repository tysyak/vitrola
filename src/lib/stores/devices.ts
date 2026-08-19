import { writable } from 'svelte/store'
import type { AdbDeviceSummary, Device, MtpDeviceSummary, UsbDeviceInfo } from '../types'

export const devices = writable<Device[]>([])
export const usbDevices = writable<UsbDeviceInfo[]>([])
export const mtpDevices = writable<MtpDeviceSummary[]>([])
export const adbDevices = writable<AdbDeviceSummary[]>([])
