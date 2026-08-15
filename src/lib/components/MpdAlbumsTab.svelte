<script lang="ts">
  import { onMount } from 'svelte'
  import { _ } from 'svelte-i18n'
  import { getMpdAlbumSongs, getMpdAlbums } from '../api/mpd'
  import { errorKeyFrom } from '../errorMap'
  import { addToQueue, clearQueue, play, playId } from '../stores/mpd'
  import type { MpdAlbumSummary, MpdSong } from '../types'
  import MpdSongRow from './MpdSongRow.svelte'
  import SearchInput from './SearchInput.svelte'

  let albums: MpdAlbumSummary[] = []
  let loading = true
  let errorKey: string | null = null
  let searchTerm = ''

  let selectedAlbum: MpdAlbumSummary | null = null
  let albumSongs: MpdSong[] = []

  $: filteredAlbums = albums.filter((album) => {
    const term = searchTerm.trim().toLowerCase()
    if (!term) return true
    return (
      album.title.toLowerCase().includes(term) ||
      album.artist_names.some((artist) => artist.toLowerCase().includes(term))
    )
  })

  onMount(async () => {
    try {
      albums = await getMpdAlbums()
    } catch (err) {
      errorKey = errorKeyFrom(err)
    } finally {
      loading = false
    }
  })

  async function openAlbum(album: MpdAlbumSummary) {
    selectedAlbum = album
    errorKey = null
    try {
      albumSongs = await getMpdAlbumSongs(album.title)
    } catch (err) {
      errorKey = errorKeyFrom(err)
    }
  }

  function back() {
    selectedAlbum = null
    albumSongs = []
  }

  function addSong(song: MpdSong) {
    addToQueue(song.file).catch((err) => (errorKey = errorKeyFrom(err)))
  }

  /** Agrega a la cola actual (sin vaciarla) y salta a reproducirla — mismo criterio que la búsqueda. */
  async function playSong(song: MpdSong) {
    errorKey = null
    try {
      const id = await addToQueue(song.file)
      await playId(id)
    } catch (err) {
      errorKey = errorKeyFrom(err)
    }
  }

  async function playAll() {
    errorKey = null
    try {
      await clearQueue()
      for (const song of albumSongs) {
        await addToQueue(song.file)
      }
      await play()
    } catch (err) {
      errorKey = errorKeyFrom(err)
    }
  }
</script>

{#if errorKey}
  <p class="error">{$_(errorKey)}</p>
{/if}

{#if selectedAlbum}
  <div class="detail-header">
    <button class="back-button" on:click={back}>← {$_('common.back')}</button>
    <div class="detail-title">
      <strong>{selectedAlbum.title}</strong>
      {#if selectedAlbum.artist_names.length > 0}
        <span class="subtitle">{selectedAlbum.artist_names.join(', ')}</span>
      {/if}
    </div>
    {#if albumSongs.length > 0}
      <button on:click={playAll}>{$_('playlists.play_all')}</button>
    {/if}
  </div>
  {#if albumSongs.length === 0}
    <p class="empty">{$_('library.empty')}</p>
  {:else}
    <ul>
      {#each albumSongs as song (song.file)}
        <MpdSongRow
          {song}
          onPlay={() => playSong(song)}
          onAdd={() => addSong(song)}
          addTitle={$_('mpd.search.add_to_queue')}
        />
      {/each}
    </ul>
  {/if}
{:else if loading}
  <p class="empty">{$_('library.empty')}</p>
{:else if albums.length === 0}
  <p class="empty">{$_('library.empty')}</p>
{:else}
  <SearchInput bind:value={searchTerm} placeholder={$_('albums.search_placeholder')} />
  {#if filteredAlbums.length === 0}
    <p class="empty">{$_('common.no_results')}</p>
  {:else}
    <div class="grid">
      {#each filteredAlbums as album (album.title)}
        <button class="card" on:click={() => openAlbum(album)}>
          <div class="cover empty"></div>
          <strong class="title" title={album.title}>{album.title}</strong>
          <span class="subtitle" title={album.artist_names.join(', ')}>
            {album.artist_names.join(', ') || '—'}
          </span>
        </button>
      {/each}
    </div>
  {/if}
{/if}

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
    gap: 1.2rem;
    margin-top: 1rem;
  }
  .card {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    text-align: left;
    background: none;
    border: none;
    padding: 0;
    cursor: pointer;
    color: var(--text);
    gap: 0.3rem;
  }
  .cover {
    width: 100%;
    aspect-ratio: 1;
    border-radius: 8px;
    background: var(--accent-bg);
    margin-bottom: 0.3rem;
  }
  .title {
    font-size: 0.92em;
    color: var(--text-h);
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .card:hover .title {
    color: var(--accent);
  }
  .subtitle {
    font-size: 0.8em;
    opacity: 0.7;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .detail-header {
    display: flex;
    align-items: center;
    gap: 0.8rem;
    margin-bottom: 1rem;
  }
  .detail-title {
    display: flex;
    flex-direction: column;
    flex-grow: 1;
    min-width: 0;
  }
  .back-button {
    background: none;
    border: none;
    color: var(--text);
    cursor: pointer;
    padding: 0.3rem 0.5rem;
    flex-shrink: 0;
  }
  .back-button:hover {
    color: var(--accent);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .empty {
    opacity: 0.7;
    margin-top: 1rem;
  }
  .error {
    color: #e5484d;
  }
</style>
