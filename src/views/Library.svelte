<script lang="ts">
  import { onMount } from 'svelte'
  import { _ } from 'svelte-i18n'
  import { open } from '@tauri-apps/plugin-dialog'
  import { getTracks } from '../lib/api/importer'
  import { tracks, importLibraryInBackground, libraryImportError, rescanLibraryInBackground } from '../lib/stores/library'
  import { backgroundTasks } from '../lib/stores/backgroundTasks'
  import TrackTable from '../lib/components/TrackTable.svelte'
  import SearchInput from '../lib/components/SearchInput.svelte'

  const IMPORT_TASK_ID = 'library-import'

  let searchTerm = ''

  // Derivado del store global, no de estado local: si el usuario navega a
  // otra vista mientras escanea y vuelve, esto sigue reflejando la
  // importación real en curso en vez de reiniciarse en `false`.
  $: importTask = $backgroundTasks.find((t) => t.id === IMPORT_TASK_ID)
  $: scanning = !!importTask

  $: filteredTracks = $tracks.filter((t) => {
    const term = searchTerm.trim().toLowerCase()
    if (!term) return true
    return (
      t.title.toLowerCase().includes(term) ||
      (t.artist_name ?? '').toLowerCase().includes(term) ||
      (t.album_title ?? '').toLowerCase().includes(term)
    )
  })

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
    <div class="actions">
      <button on:click={() => void rescanLibraryInBackground()} disabled={scanning} title={$_('library.rescan_hint')}>
        {scanning ? $_('library.scanning') : $_('library.rescan_button')}
      </button>
      <button on:click={pickAndImport} disabled={scanning}>{$_('library.import_button')}</button>
    </div>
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
    {#if $tracks.length > 0}
      <SearchInput bind:value={searchTerm} placeholder={$_('library.search_placeholder')} />
    {/if}

    {#if $tracks.length === 0}
      <p class="empty">{$_('library.empty')}</p>
    {:else if filteredTracks.length === 0}
      <p class="empty">{$_('common.no_results')}</p>
    {:else}
      <TrackTable tracks={filteredTracks} />
    {/if}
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
  .actions {
    display: flex;
    gap: 0.5rem;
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
