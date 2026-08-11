<script lang="ts">
  import { onMount } from 'svelte'
  import { _, locale as i18nLocale } from 'svelte-i18n'
  import { setLocale as persistLocale } from '../lib/api/settings'
  import { getPathConfig, previewPathTemplate, setPathConfig } from '../lib/api/pathRouter'
  import { setTheme, theme } from '../lib/stores/settings'
  import { errorKeyFrom } from '../lib/errorMap'
  import type { AppConfig } from '../lib/types'

  type TemplateKey = keyof AppConfig['templates']
  const templateKeys: TemplateKey[] = ['format_album', 'format_track', 'format_playlist', 'format_mix']
  const templateLabels: Record<TemplateKey, string> = {
    format_album: 'settings.templates.album',
    format_track: 'settings.templates.track',
    format_playlist: 'settings.templates.playlist',
    format_mix: 'settings.templates.mix',
  }

  let config: AppConfig | null = null
  let previews: Partial<Record<TemplateKey, string>> = {}
  let errorKey: string | null = null
  let saved = false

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
  }

  async function onLocaleChange(event: Event) {
    const value = (event.currentTarget as HTMLSelectElement).value
    await persistLocale(value)
    i18nLocale.set(value)
  }

  async function save() {
    if (!config) return
    errorKey = null
    saved = false
    try {
      await setPathConfig(config)
      await refreshPreviews()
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
    <select value={$theme} on:change={(e) => setTheme((e.currentTarget as HTMLSelectElement).value === 'light' ? 'light' : 'dark')}>
      <option value="dark">{$_('settings.theme.dark')}</option>
      <option value="light">{$_('settings.theme.light')}</option>
    </select>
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
    </fieldset>

    <fieldset>
      <legend>{$_('settings.templates.section')}</legend>
      {#each templateKeys as key (key)}
        <label>
          {$_(templateLabels[key])}
          <input
            type="text"
            bind:value={config.templates[key]}
            on:input={refreshPreviews}
          />
        </label>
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
  .saved {
    margin-left: 0.6rem;
    opacity: 0.8;
  }
  .error {
    color: #e5484d;
  }
</style>
