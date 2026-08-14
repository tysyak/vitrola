<script lang="ts">
  import MpdArt from './MpdArt.svelte'
  import type { MpdSong } from '../types'

  export let song: MpdSong
  export let active = false
  /** Si se pasa, el título es clickeable (fila de cola). */
  export let onPlay: (() => void) | null = null
  /** Si se pasa, muestra un botón "+" (búsqueda / detalle de álbum-artista). */
  export let onAdd: (() => void) | null = null
  /** Si se pasa, muestra un botón "×" (fila de cola). */
  export let onRemove: (() => void) | null = null
  export let addTitle = ''
  export let removeTitle = ''

  function formatDuration(seconds: number | null): string {
    if (seconds === null) return '—'
    const m = Math.floor(seconds / 60)
    const s = Math.floor(seconds % 60)
    return `${m}:${s.toString().padStart(2, '0')}`
  }

  $: label = song.title ?? song.file
</script>

<li class:active>
  <MpdArt uri={song.file} size={32} />
  {#if onPlay}
    <button class="track-button" on:click={onPlay}>
      {label}{#if song.artist} — {song.artist}{/if}
    </button>
  {:else}
    <span class="track-button">{label}{#if song.artist} — {song.artist}{/if}</span>
  {/if}
  <span class="format">{formatDuration(song.duration)}</span>
  {#if onAdd}
    <button class="remove-button add-button" on:click={onAdd} title={addTitle}>+</button>
  {/if}
  {#if onRemove}
    <button class="remove-button" on:click={onRemove} title={removeTitle}>×</button>
  {/if}
</li>

<style>
  li {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    border-radius: 6px;
    padding: 0.4rem 0.6rem;
    border-bottom: 1px solid var(--border);
  }
  li.active {
    background: var(--accent-bg);
  }
  li.active .track-button {
    color: var(--accent);
    font-weight: 600;
  }
  .track-button {
    flex-grow: 1;
    text-align: left;
    background: none;
    border: none;
    padding: 0.2rem;
    color: var(--text);
    cursor: pointer;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .format {
    opacity: 0.6;
    font-size: 0.8em;
    flex-shrink: 0;
  }
  .remove-button {
    background: none;
    border: none;
    color: var(--text);
    opacity: 0.6;
    cursor: pointer;
    padding: 0.2rem 0.5rem;
    font-size: 1.2em;
    line-height: 1;
  }
  .remove-button:hover {
    opacity: 1;
    color: #e5484d;
  }
  .remove-button.add-button:hover {
    color: var(--accent);
  }
</style>
