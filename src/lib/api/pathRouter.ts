import { invoke } from '@tauri-apps/api/core'
import type { AppConfig } from '../types'

export const getPathConfig = () => invoke<AppConfig>('get_path_config')
export const setPathConfig = (config: AppConfig) => invoke<void>('set_path_config', { config })
export const previewPathTemplate = (template: string) =>
  invoke<string>('preview_path_template', { template })
export const getDefaultTemplates = () => invoke<AppConfig['templates']>('get_default_templates')
