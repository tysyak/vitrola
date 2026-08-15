<script lang="ts">
  import { _ } from 'svelte-i18n'
  import { errorKeyFrom } from '../errorMap'
  import { addToQueue, playId, search } from '../stores/mpd'
  import type { MpdSong } from '../types'
  import Icon from './Icon.svelte'
  import MpdSongRow from './MpdSongRow.svelte'

  let searchQuery = ''
  let searchResults: MpdSong[] = []
  let searching = false
  let errorKey: string | null = null

  async function handleSearch() {
    if (!searchQuery.trim()) return
    searching = true
    errorKey = null
    try {
      searchResults = await search(searchQuery)
    } catch (err) {
      errorKey = errorKeyFrom(err)
    } finally {
      searching = false
    }
  }

  function handleAddToQueue(song: MpdSong) {
    addToQueue(song.file).catch((err) => (errorKey = errorKeyFrom(err)))
  }

  /** Agrega a la cola actual (sin vaciarla) y salta a reproducirla. */
  async function handlePlaySearchResult(song: MpdSong) {
    errorKey = null
    try {
      const id = await addToQueue(song.file)
      await playId(id)
    } catch (err) {
      errorKey = errorKeyFrom(err)
    }
  }
</script>

{#if errorKey}
  <p class="error">{$_(errorKey)}</p>
{/if}

<div class="search-row">
  <input
    type="text"
    bind:value={searchQuery}
    placeholder={$_('mpd.search.placeholder')}
    on:keydown={(e) => e.key === 'Enter' && handleSearch()}
  />
  <button class="search-button" on:click={handleSearch} disabled={searching} title={$_('mpd.search.button')}>
    <Icon name="search" size={16} />
  </button>
</div>
{#if searchResults.length === 0}
  <p class="empty">{$_('mpd.search.empty')}</p>
{:else}
  <ul>
    {#each searchResults as song (song.file)}
      <MpdSongRow
        {song}
        onPlay={() => handlePlaySearchResult(song)}
        onAdd={() => handleAddToQueue(song)}
        addTitle={$_('mpd.search.add_to_queue')}
      />
    {/each}
  </ul>
{/if}

<style>
  .search-row {
    display: flex;
    gap: 0.5rem;
    margin-bottom: 0.6rem;
  }
  .search-row input {
    flex-grow: 1;
  }
  .search-button {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 34px;
    height: 34px;
    flex-shrink: 0;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: none;
    color: var(--text);
    cursor: pointer;
  }
  .search-button:hover:not(:disabled) {
    background: var(--hover-bg);
    color: var(--accent);
  }
  .search-button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  ul {
    list-style: none;
    margin: 0;
    /* Espacio para que el botón flotante de "subir arriba" (App.svelte,
       fixed en la esquina inferior derecha) no tape el botón "+" de la
       última fila de resultados al scrollear hasta el final. */
    padding: 0 0 4.5rem;
  }
  .empty {
    opacity: 0.7;
    margin-top: 1rem;
  }
  .error {
    color: #e5484d;
  }
</style>
