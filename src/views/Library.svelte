<script lang="ts">
  import { onMount } from 'svelte'
  import { _ } from 'svelte-i18n'
  import { open } from '@tauri-apps/plugin-dialog'
  import { getTracks } from '../lib/api/importer'
  import { tracks, importLibraryInBackground, libraryImportError } from '../lib/stores/library'
  import { backgroundTasks } from '../lib/stores/backgroundTasks'
  import TrackTable from '../lib/components/TrackTable.svelte'

  const IMPORT_TASK_ID = 'library-import'

  // Derivado del store global, no de estado local: si el usuario navega a
  // otra vista mientras escanea y vuelve, esto sigue reflejando la
  // importación real en curso en vez de reiniciarse en `false`.
  $: importTask = $backgroundTasks.find((t) => t.id === IMPORT_TASK_ID)
  $: scanning = !!importTask

  async function refresh() {
    tracks.set(await getTracks())
  }

  async function pickAndImport() {
    const selected = await open({ directory: true, multiple: false })
    if (!selected || Array.isArray(selected)) return
    void importLibraryInBackground(selected)
  }

  onMount(() => {
    // El puente IPC de Tauri (`window.__TAURI_INTERNALS__`) puede no estar
    // listo todavía en el primer paint (carrera de arranque); se ignora en
    // vez de dejar un rechazo de promesa sin capturar — la lista se vuelve
    // a pedir de todos modos al terminar una importación.
    refresh().catch(() => {})
  })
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
      {#if importTask?.progress}
        <progress value={importTask.progress.current} max={importTask.progress.total}></progress>
        <p class="progress-text">{$_(importTask.labelKey, { values: importTask.labelValues })}</p>
      {:else}
        <progress></progress>
        <p class="progress-text">{$_('library.scanning')}</p>
      {/if}
    </div>
  {/if}

  {#if $libraryImportError}
    <p class="error">{$_($libraryImportError)}</p>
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
