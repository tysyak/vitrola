<script lang="ts">
  import { onDestroy, onMount } from 'svelte'
  import { _ } from 'svelte-i18n'
  import { open } from '@tauri-apps/plugin-dialog'
  import { listen, type UnlistenFn } from '@tauri-apps/api/event'
  import { getTracks, importLibrary } from '../lib/api/importer'
  import { tracks } from '../lib/stores/library'
  import { errorKeyFrom } from '../lib/errorMap'
  import TrackTable from '../lib/components/TrackTable.svelte'

  interface ScanProgress {
    scanned: number
    total: number
    current_file: string
  }

  let scanning = false
  let errorKey: string | null = null
  let progress: ScanProgress | null = null
  let unlisten: UnlistenFn | null = null

  async function refresh() {
    tracks.set(await getTracks())
  }

  async function pickAndImport() {
    const selected = await open({ directory: true, multiple: false })
    if (!selected || Array.isArray(selected)) return

    scanning = true
    errorKey = null
    progress = null

    // Escuchar el progreso ANTES de disparar la importación: el escaneo
    // corre en un hilo aparte y puede emitir el primer evento casi de
    // inmediato en bibliotecas grandes.
    unlisten = await listen<ScanProgress>('vitrola://import-progress', (event) => {
      progress = event.payload
    })

    try {
      await importLibrary(selected)
      await refresh()
    } catch (err) {
      errorKey = errorKeyFrom(err)
    } finally {
      unlisten?.()
      unlisten = null
      scanning = false
      progress = null
    }
  }

  onMount(() => {
    // El puente IPC de Tauri (`window.__TAURI_INTERNALS__`) puede no estar
    // listo todavía en el primer paint (carrera de arranque); se ignora en
    // vez de dejar un rechazo de promesa sin capturar — la lista se vuelve
    // a pedir de todos modos al terminar una importación.
    refresh().catch(() => {})
  })
  onDestroy(() => unlisten?.())
</script>

<section>
  <header>
    <h2>{$_('menu.songs')}</h2>
    <button on:click={pickAndImport} disabled={scanning}>
      {scanning ? $_('library.scanning') : $_('library.import_button')}
    </button>
  </header>

  {#if scanning}
    <div class="progress-block">
      {#if progress && progress.total > 0}
        <progress value={progress.scanned} max={progress.total}></progress>
        <p class="progress-text">
          {$_('library.scan_progress', {
            values: { file: progress.current_file, scanned: progress.scanned, total: progress.total },
          })}
        </p>
      {:else}
        <progress></progress>
        <p class="progress-text">{$_('library.scanning')}</p>
      {/if}
    </div>
  {/if}

  {#if errorKey}
    <p class="error">{$_(errorKey)}</p>
  {/if}

  {#if !scanning}
    <TrackTable tracks={$tracks} />
  {/if}
</section>

<style>
  section {
    padding: 1.5rem;
    width: 100%;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 1rem;
  }
  .progress-block {
    margin-bottom: 1rem;
  }
  progress {
    width: 100%;
    height: 8px;
    accent-color: var(--accent);
  }
  .progress-text {
    margin: 0.4rem 0 0;
    font-size: 0.85em;
    opacity: 0.75;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .error {
    color: #e5484d;
  }
</style>
