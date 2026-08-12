<script lang="ts">
  import { _ } from 'svelte-i18n'
  import { currentTrack, playbackState, playFromQueue } from '../stores/player'
  import { addToQueue } from '../stores/queue'
  import { coverArtSrc } from '../coverArt'
  import Icon from './Icon.svelte'
  import type { Track } from '../types'

  export let tracks: Track[]
  /** Oculta la columna Álbum cuando ya estamos dentro del detalle de un álbum. */
  export let showAlbumColumn = true
  /** Oculta la columna Artista cuando ya estamos dentro del detalle de un artista. */
  export let showArtistColumn = true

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
    // Clic en la carátula/miniatura de una fila arma la cola con la lista
    // completa que se está viendo, empezando en esa pista — así
    // Siguiente/Anterior tienen algo por donde moverse.
    const index = tracks.findIndex((t) => t.id === track.id)
    playFromQueue(tracks, index === -1 ? 0 : index)
  }

  function handleAddToQueue(track: Track) {
    addToQueue(track)
  }
</script>

{#if tracks.length === 0}
  <p class="empty">{$_('library.empty')}</p>
{:else}
  <table>
    <thead>
      <tr>
        <th></th>
        <th>{$_('library.column_title')}</th>
        {#if showArtistColumn}
          <th>{$_('library.column_artist')}</th>
        {/if}
        {#if showAlbumColumn}
          <th>{$_('library.column_album')}</th>
        {/if}
        <th>{$_('library.column_format')}</th>
        <th>{$_('library.column_duration')}</th>
      </tr>
    </thead>
    <tbody>
      {#each tracks as track (track.id)}
        {@const cover = coverArtSrc(track.cover_art_path)}
        {@const isLoadingThis = $currentTrack?.id === track.id && $playbackState === 'Loading'}
        <tr class:playing={$currentTrack?.id === track.id}>
          <td class="row-actions">
            <button
              class="thumb"
              class:empty={!cover}
              disabled={$playbackState === 'Loading'}
              on:click={() => handlePlay(track)}
              title={isLoadingThis ? $_('player.loading') : $_('player.play')}
            >
              {#if cover}
                <img src={cover} alt="" />
              {/if}
              <span class="overlay">
                {#if isLoadingThis}
                  <span class="loading-dot"></span>
                {:else}
                  <Icon name="play" size={13} />
                {/if}
              </span>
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
          {#if showArtistColumn}
            <td>{track.artist_name ?? '—'}</td>
          {/if}
          {#if showAlbumColumn}
            <td>{track.album_title ?? '—'}</td>
          {/if}
          <td>{track.format.toUpperCase()}</td>
          <td>{formatDuration(track.duration_seconds)}</td>
        </tr>
      {/each}
    </tbody>
  </table>
{/if}

<style>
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
    align-items: center;
    gap: 0.4rem;
    white-space: nowrap;
  }
  .thumb {
    position: relative;
    width: 32px;
    height: 32px;
    flex-shrink: 0;
    padding: 0;
    border: none;
    border-radius: 5px;
    overflow: hidden;
    background: var(--accent-bg);
    cursor: pointer;
  }
  .thumb:disabled {
    cursor: default;
  }
  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .thumb .overlay {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    color: #fff;
    background: rgba(0, 0, 0, 0.15);
    opacity: 0;
    transition: opacity 0.1s ease;
  }
  .thumb.empty .overlay {
    color: var(--accent);
    background: none;
    opacity: 1;
  }
  .thumb:hover .overlay,
  .thumb:focus-visible .overlay {
    opacity: 1;
    background: rgba(0, 0, 0, 0.35);
  }
  .loading-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: currentColor;
    animation: pulse 1s ease-in-out infinite;
  }
  @keyframes pulse {
    0%,
    100% {
      opacity: 0.3;
      transform: scale(0.85);
    }
    50% {
      opacity: 1;
      transform: scale(1);
    }
  }
  .queue-button {
    font-size: 0.8em;
    padding: 0.2rem 0.5rem;
    line-height: 1;
    flex-shrink: 0;
  }
  .empty {
    color: var(--text);
    opacity: 0.7;
  }
</style>
