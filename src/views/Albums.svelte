<script lang="ts">
  import { onMount } from 'svelte'
  import { _ } from 'svelte-i18n'
  import { getAlbums } from '../lib/api/importer'
  import { albums } from '../lib/stores/library'
  import { coverArtSrc } from '../lib/coverArt'
  import { openAlbum } from '../lib/stores/view'
  import SearchInput from '../lib/components/SearchInput.svelte'

  let searchTerm = ''

  $: filteredAlbums = $albums.filter((a) => {
    const term = searchTerm.trim().toLowerCase()
    if (!term) return true
    return (
      a.title.toLowerCase().includes(term) ||
      a.artist_names.some((name) => name.toLowerCase().includes(term))
    )
  })

  onMount(() => {
    getAlbums()
      .then((result) => albums.set(result))
      .catch(() => {})
  })
</script>

<section>
  <header>
    <h2>{$_('menu.albums')}</h2>
  </header>

  {#if $albums.length > 0}
    <SearchInput bind:value={searchTerm} placeholder={$_('albums.search_placeholder')} />
  {/if}

  {#if $albums.length === 0}
    <p class="empty">{$_('library.empty')}</p>
  {:else if filteredAlbums.length === 0}
    <p class="empty">{$_('common.no_results')}</p>
  {:else}
    <div class="grid">
      {#each filteredAlbums as album (album.title)}
        {@const artists = album.artist_names.join(', ')}
        <button class="card" on:click={() => openAlbum(album)}>
          <div class="cover" class:empty={!coverArtSrc(album.cover_art_path)}>
            {#if coverArtSrc(album.cover_art_path)}
              <img src={coverArtSrc(album.cover_art_path)} alt="" />
            {/if}
          </div>
          <strong class="title" title={album.title}>{album.title}</strong>
          <span class="subtitle" title={artists}>{artists || '—'}</span>
        </button>
      {/each}
    </div>
  {/if}
</section>

<style>
  section {
    padding: 1.5rem;
    width: 100%;
  }
  header {
    margin-bottom: 1rem;
  }
  .empty {
    opacity: 0.7;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
    gap: 1.2rem;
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
    overflow: hidden;
    margin-bottom: 0.3rem;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.12);
  }
  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .title {
    font-size: 0.92em;
    color: var(--text-h);
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .subtitle {
    font-size: 0.8em;
    opacity: 0.7;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .card:hover .title {
    color: var(--accent);
  }
</style>
