<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { _, locale as i18nLocale } from 'svelte-i18n'
  import { open } from '@tauri-apps/plugin-dialog'
  import { setLocale as persistLocale } from '../lib/api/settings'
  import { getDefaultTemplates, getPathConfig, previewPathTemplate, setPathConfig } from '../lib/api/pathRouter'
  import { getYoutubeDownloadDir } from '../lib/api/youtube'
  import { getOutputDevice, getOutputDevices, setOutputDevice } from '../lib/api/audio'
  import { setTheme, theme, type ThemeName } from '../lib/stores/settings'
  import { errorKeyFrom } from '../lib/errorMap'
  import Icon from '../lib/components/Icon.svelte'
  import type { AppConfig, OutputDeviceInfo } from '../lib/types'

  type TemplateKey = keyof AppConfig['templates']
  const templateKeys: TemplateKey[] = ['format_album', 'format_track', 'format_playlist', 'format_mix']
  const templateLabels: Record<TemplateKey, string> = {
    format_album: 'settings.templates.album',
    format_track: 'settings.templates.track',
    format_playlist: 'settings.templates.playlist',
    format_mix: 'settings.templates.mix',
  }
  /** Los placeholders "de fábrica" que documenta cada plantilla (ver
   * CLAUDE.md, módulo 9) — el motor de renderizado en Rust en realidad
   * acepta cualquiera de estos en cualquier plantilla, pero limitarlos acá
   * a los que tienen sentido por tipo evita ofrecer opciones confusas
   * (p. ej. `playlist_name` dentro de la plantilla de pista suelta). */
  const templatePlaceholders: Record<TemplateKey, string[]> = {
    format_album: [
      'album_artist',
      'album_title',
      'album_explicit',
      'track_volume_num_optional',
      'album_track_num',
      'artist_name',
      'track_title',
    ],
    format_track: ['artist_name', 'track_title', 'track_explicit'],
    format_playlist: ['playlist_name', 'list_pos', 'artist_name', 'track_title'],
    format_mix: ['mix_name', 'artist_name', 'track_title'],
  }

  let config: AppConfig | null = null
  let previews: Partial<Record<TemplateKey, string>> = {}
  let errorKey: string | null = null
  let saved = false
  let effectiveYoutubeDownloadDir = ''
  let outputDevices: OutputDeviceInfo[] = []
  let selectedOutputDevice: string | null = null
  let templateInputs: Partial<Record<TemplateKey, HTMLInputElement>> = {}

  async function refreshPreviews() {
    if (!config) return
    const current = config
    const results: Partial<Record<TemplateKey, string>> = {}
    for (const key of templateKeys) {
      results[key] = await previewPathTemplate(current.templates[key])
    }
    previews = results
  }

  async function refresh() {
    config = await getPathConfig()
    await refreshPreviews()
    effectiveYoutubeDownloadDir = await getYoutubeDownloadDir().catch(() => '')
    await refreshOutputDevices()
    selectedOutputDevice = await getOutputDevice().catch(() => null)
  }

  async function refreshOutputDevices() {
    outputDevices = await getOutputDevices().catch(() => [])
  }

  async function onOutputDeviceChange(event: Event) {
    const value = (event.currentTarget as HTMLSelectElement).value
    selectedOutputDevice = value || null
    await setOutputDevice(selectedOutputDevice)
  }

  async function onLocaleChange(event: Event) {
    const value = (event.currentTarget as HTMLSelectElement).value
    await persistLocale(value)
    i18nLocale.set(value)
  }

  async function pickYoutubeDownloadPath() {
    if (!config) return
    const selected = await open({ directory: true, multiple: false })
    if (!selected || Array.isArray(selected)) return
    config.paths.youtube_download_path = selected
  }

  function resetYoutubeDownloadPath() {
    if (!config) return
    config.paths.youtube_download_path = null
  }

  /** Inserta `{placeholder}` en el punto donde estaba el cursor (o al
   * final si el input todavía no tuvo foco) en vez de solo agregarlo al
   * final — así también sirve para completar una plantilla a medio
   * escribir sin tener que retocarla a mano. */
  async function insertPlaceholder(key: TemplateKey, placeholder: string) {
    if (!config) return
    const input = templateInputs[key]
    const current = config.templates[key]
    const start = input?.selectionStart ?? current.length
    const end = input?.selectionEnd ?? current.length
    const token = `{${placeholder}}`
    config.templates[key] = current.slice(0, start) + token + current.slice(end)
    await refreshPreviews()

    await tick()
    input?.focus()
    const cursor = start + token.length
    input?.setSelectionRange(cursor, cursor)
  }

  async function restoreDefaultTemplates() {
    if (!config) return
    config.templates = await getDefaultTemplates()
    await refreshPreviews()
  }

  async function save() {
    if (!config) return
    errorKey = null
    saved = false
    try {
      await setPathConfig(config)
      await refreshPreviews()
      effectiveYoutubeDownloadDir = await getYoutubeDownloadDir().catch(() => '')
      saved = true
    } catch (err) {
      errorKey = errorKeyFrom(err)
    }
  }

  onMount(refresh)
</script>

<section>
  <h2>{$_('menu.settings')}</h2>

  {#if errorKey}
    <p class="error">{$_(errorKey)}</p>
  {/if}

  <fieldset>
    <legend>{$_('settings.locale.label')}</legend>
    <select value={$i18nLocale} on:change={onLocaleChange}>
      <option value="es">Español</option>
      <option value="en">English</option>
    </select>
  </fieldset>

  <fieldset>
    <legend>{$_('settings.theme.label')}</legend>
    <select
      value={$theme}
      on:change={(e) => {
        const value = (e.currentTarget as HTMLSelectElement).value
        const valid: ThemeName[] = ['light', 'system', 'dark', 'ocean']
        setTheme(valid.includes(value as ThemeName) ? (value as ThemeName) : 'ocean')
      }}
    >
      <option value="ocean">{$_('settings.theme.ocean')}</option>
      <option value="system">{$_('settings.theme.system')}</option>
      <option value="dark">{$_('settings.theme.dark')}</option>
      <option value="light">{$_('settings.theme.light')}</option>
    </select>
  </fieldset>

  <fieldset>
    <legend>{$_('settings.output_device.label')}</legend>
    <div class="output-device-row">
      <select value={selectedOutputDevice ?? ''} on:change={onOutputDeviceChange}>
        <option value="">{$_('settings.output_device.system_default')}</option>
        {#each outputDevices as device (device.id)}
          <option value={device.id}>{device.name}</option>
        {/each}
      </select>
      <button type="button" on:click={refreshOutputDevices} title={$_('common.refresh')} aria-label={$_('common.refresh')}>
        <Icon name="refresh" size={16} />
      </button>
    </div>
  </fieldset>

  {#if config}
    <fieldset>
      <legend>{$_('settings.paths.section')}</legend>
      <label>
        {$_('settings.paths.download_base_path')}
        <input type="text" bind:value={config.paths.download_base_path} />
      </label>
      <label>
        {$_('settings.paths.ffmpeg_binary')}
        <input type="text" bind:value={config.paths.path_binary_ffmpeg} />
      </label>
      <label>
        {$_('settings.paths.ytdlp_binary')}
        <input type="text" bind:value={config.paths.path_binary_ytdlp} />
      </label>
      <label>
        {$_('settings.paths.youtube_download_path')}
        <div class="path-picker">
          <input type="text" value={config.paths.youtube_download_path ?? effectiveYoutubeDownloadDir} readonly />
          <button type="button" on:click={pickYoutubeDownloadPath}>{$_('settings.paths.choose_folder')}</button>
          {#if config.paths.youtube_download_path}
            <button type="button" on:click={resetYoutubeDownloadPath}>{$_('settings.paths.reset_default')}</button>
          {/if}
        </div>
      </label>
    </fieldset>

    <fieldset class="templates-fieldset">
      <legend>{$_('settings.templates.section')}</legend>
      <button type="button" class="restore-defaults" on:click={restoreDefaultTemplates}>
        {$_('settings.templates.restore_defaults')}
      </button>
      {#each templateKeys as key (key)}
        <label for={`template-${key}`}>{$_(templateLabels[key])}</label>
        <div class="placeholder-chips">
          {#each templatePlaceholders[key] as placeholder (placeholder)}
            <button type="button" class="chip" on:click={() => insertPlaceholder(key, placeholder)}>
              {`{${placeholder}}`}
            </button>
          {/each}
        </div>
        <input
          id={`template-${key}`}
          type="text"
          bind:value={config.templates[key]}
          bind:this={templateInputs[key]}
          on:input={refreshPreviews}
        />
        {#if previews[key]}
          <p class="preview">{$_('settings.templates.preview')}: {previews[key]}</p>
        {/if}
      {/each}
    </fieldset>

    <button on:click={save}>{$_('common.save')}</button>
    {#if saved}<span class="saved">{$_('settings.saved')}</span>{/if}
  {/if}
</section>

<style>
  section {
    padding: 1.5rem;
    width: 100%;
    max-width: 640px;
  }
  fieldset {
    border: 1px solid var(--border);
    border-radius: 8px;
    margin-bottom: 1rem;
    padding: 0.8rem 1rem;
  }
  label {
    display: block;
    margin-bottom: 0.6rem;
    font-size: 0.9em;
  }
  input,
  select {
    display: block;
    width: 100%;
    margin-top: 0.2rem;
    padding: 0.35rem 0.5rem;
    box-sizing: border-box;
  }
  .preview {
    font-size: 0.8em;
    opacity: 0.7;
    margin: -0.3rem 0 0.6rem;
  }
  .templates-fieldset {
    position: relative;
  }
  .restore-defaults {
    position: absolute;
    top: 0.65rem;
    right: 1rem;
    font-size: 0.78em;
    padding: 0.3rem 0.6rem;
  }
  .placeholder-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    margin: 0.3rem 0;
  }
  .chip {
    font-size: 0.76em;
    font-family: monospace;
    padding: 0.15rem 0.45rem;
    background: var(--accent-bg);
    color: var(--accent);
    border: none;
    border-radius: 999px;
  }
  .chip:hover {
    background: var(--accent);
    color: #fff;
  }
  .path-picker {
    display: flex;
    gap: 0.4rem;
    margin-top: 0.2rem;
  }
  .path-picker input {
    width: auto;
    flex-grow: 1;
    margin-top: 0;
    opacity: 0.8;
  }
  .path-picker button {
    flex-shrink: 0;
    white-space: nowrap;
  }
  .output-device-row {
    display: flex;
    gap: 0.4rem;
    align-items: center;
  }
  .output-device-row select {
    margin-top: 0;
  }
  .output-device-row button {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    width: 34px;
    height: 34px;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: none;
    color: var(--text);
    cursor: pointer;
  }
  .output-device-row button:hover {
    background: var(--hover-bg);
    color: var(--accent);
  }
  .saved {
    margin-left: 0.6rem;
    opacity: 0.8;
  }
  .error {
    color: #e5484d;
  }
</style>
