import { writable } from 'svelte/store'
import type { Device, UsbDeviceInfo } from '../types'

export const devices = writable<Device[]>([])
export const usbDevices = writable<UsbDeviceInfo[]>([])
