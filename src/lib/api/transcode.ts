import { invoke } from '@tauri-apps/api/core'

export interface TranscodeParams {
  sourcePath: string
  sourceHash: string
  targetFormat: string
  targetBitrate?: number
}

export const transcodeTrack = (params: TranscodeParams) =>
  invoke<string>('transcode_track', { ...params })
