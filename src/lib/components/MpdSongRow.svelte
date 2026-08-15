<script lang="ts">
  import { _ } from 'svelte-i18n'
  import Icon from './Icon.svelte'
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
  {#if onPlay}
    <button class="thumb" on:click={onPlay} title={$_('player.play')}>
      <MpdArt uri={song.file} size={32} />
      <span class="overlay"><Icon name="play" size={13} /></span>
    </button>
  {:else}
    <MpdArt uri={song.file} size={32} />
  {/if}
  <span class="track-button">{label}{#if song.artist} — {song.artist}{/if}</span>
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
    display: block;
    flex-grow: 1;
    padding: 0.2rem;
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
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
    cursor: pointer;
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
  .thumb:hover .overlay,
  .thumb:focus-visible .overlay {
    opacity: 1;
    background: rgba(0, 0, 0, 0.35);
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
