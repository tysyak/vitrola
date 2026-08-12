<script lang="ts">
  import { onDestroy, onMount } from 'svelte'
  import { _ } from 'svelte-i18n'
  import { open } from '@tauri-apps/plugin-dialog'
  import { listen, type UnlistenFn } from '@tauri-apps/api/event'
  import { getTracks, importLibrary } from '../lib/api/importer'
  import { tracks } from '../lib/stores/library'
  import { currentTrack, playbackState, playFromQueue } from '../lib/stores/player'
  import { addToQueue } from '../lib/stores/queue'
  import { errorKeyFrom } from '../lib/errorMap'
  import type { Track } from '../lib/types'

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
    unlisten = await listen<ScanProgress>('furina://import-progress', (event) => {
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

  function formatDuration(seconds: number | null): string {
    if (seconds === null) return '—'
    const m = Math.floor(seconds / 60)
    const s = seconds % 60
    return `${m}:${s.toString().padStart(2, '0')}`
  }

  function handlePlay(track: Track) {
    // Abrir+sondear el contenedor sigue tomando un instante aunque ya no
    // se decodifique el archivo entero por adelantado. Sin bloquear el
    // botón mientras tanto, un segundo click sobre CUALQUIER fila cancela
    // ese arranque en curso y lo reinicia — mejor no dar pie a eso.
    if ($playbackState === 'Loading') return
    // "Reproducir" en una fila arma la cola con la lista completa que se
    // está viendo, empezando en esa pista — así Siguiente/Anterior tienen
    // algo por donde moverse.
    const index = $tracks.findIndex((t) => t.id === track.id)
    playFromQueue($tracks, index === -1 ? 0 : index)
  }

  function handleAddToQueue(track: Track) {
    addToQueue(track)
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
    <h2>{$_('menu.library')}</h2>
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
    {#if $tracks.length === 0}
      <p class="empty">{$_('library.empty')}</p>
    {:else}
      <table>
        <thead>
          <tr>
            <th></th>
            <th>{$_('library.column_title')}</th>
            <th>{$_('library.column_artist')}</th>
            <th>{$_('library.column_album')}</th>
            <th>{$_('library.column_format')}</th>
            <th>{$_('library.column_duration')}</th>
          </tr>
        </thead>
        <tbody>
          {#each $tracks as track (track.id)}
            <tr class:playing={$currentTrack?.id === track.id}>
              <td class="row-actions">
                <button
                  class="play-button"
                  disabled={$playbackState === 'Loading'}
                  on:click={() => handlePlay(track)}
                >
                  {$currentTrack?.id === track.id && $playbackState === 'Loading'
                    ? $_('player.loading')
                    : $_('player.play')}
                </button>
                <button
                  class="queue-button"
                  on:click={() => handleAddToQueue(track)}
                  title={$_('player.queue_add')}
                >
                  +
                </button>
              </td>
              <td>{track.title}</td>
              <td>{track.artist_name ?? '—'}</td>
              <td>{track.album_title ?? '—'}</td>
              <td>{track.format.toUpperCase()}</td>
              <td>{formatDuration(track.duration_seconds)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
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
  tr.playing {
    background: var(--accent-bg);
  }
  .row-actions {
    display: flex;
    gap: 0.3rem;
    white-space: nowrap;
  }
  .play-button {
    font-size: 0.8em;
    padding: 0.2rem 0.5rem;
  }
  .queue-button {
    font-size: 0.8em;
    padding: 0.2rem 0.5rem;
    line-height: 1;
  }
  .empty {
    color: var(--text);
    opacity: 0.7;
  }
  .error {
    color: #e5484d;
  }
</style>
