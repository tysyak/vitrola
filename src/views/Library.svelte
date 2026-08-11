<script lang="ts">
  import { onMount } from 'svelte'
  import { _ } from 'svelte-i18n'
  import { open } from '@tauri-apps/plugin-dialog'
  import { getTracks, importLibrary } from '../lib/api/importer'
  import { tracks } from '../lib/stores/library'
  import { errorKeyFrom } from '../lib/errorMap'

  let scanning = false
  let errorKey: string | null = null

  async function refresh() {
    tracks.set(await getTracks())
  }

  async function pickAndImport() {
    const selected = await open({ directory: true, multiple: false })
    if (!selected || Array.isArray(selected)) return

    scanning = true
    errorKey = null
    try {
      await importLibrary(selected)
      await refresh()
    } catch (err) {
      errorKey = errorKeyFrom(err)
    } finally {
      scanning = false
    }
  }

  function formatDuration(seconds: number | null): string {
    if (seconds === null) return '—'
    const m = Math.floor(seconds / 60)
    const s = seconds % 60
    return `${m}:${s.toString().padStart(2, '0')}`
  }

  onMount(refresh)
</script>

<section>
  <header>
    <h2>{$_('menu.library')}</h2>
    <button on:click={pickAndImport} disabled={scanning}>
      {scanning ? $_('library.scanning') : $_('library.import_button')}
    </button>
  </header>

  {#if errorKey}
    <p class="error">{$_(errorKey)}</p>
  {/if}

  {#if $tracks.length === 0 && !scanning}
    <p class="empty">{$_('library.empty')}</p>
  {:else}
    <table>
      <thead>
        <tr>
          <th>{$_('library.column_title')}</th>
          <th>{$_('library.column_format')}</th>
          <th>{$_('library.column_duration')}</th>
        </tr>
      </thead>
      <tbody>
        {#each $tracks as track (track.id)}
          <tr>
            <td>{track.title}</td>
            <td>{track.format.toUpperCase()}</td>
            <td>{formatDuration(track.duration_seconds)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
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
  table {
    width: 100%;
    border-collapse: collapse;
  }
  th,
  td {
    text-align: left;
    padding: 0.4rem 0.6rem;
    border-bottom: 1px solid var(--border);
  }
  .empty {
    color: var(--text);
    opacity: 0.7;
  }
  .error {
    color: #e5484d;
  }
</style>
