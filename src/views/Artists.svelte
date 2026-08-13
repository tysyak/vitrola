<script lang="ts">
  import { onMount } from 'svelte'
  import { _ } from 'svelte-i18n'
  import { getArtists } from '../lib/api/importer'
  import { artists } from '../lib/stores/library'
  import { coverArtSrc } from '../lib/coverArt'
  import { openArtist } from '../lib/stores/view'
  import SearchInput from '../lib/components/SearchInput.svelte'

  let searchTerm = ''

  $: filteredArtists = $artists.filter((a) =>
    a.name.toLowerCase().includes(searchTerm.trim().toLowerCase()),
  )

  onMount(() => {
    getArtists()
      .then((result) => artists.set(result))
      .catch(() => {})
  })
</script>

<section>
  <header>
    <h2>{$_('menu.artists')}</h2>
  </header>

  {#if $artists.length > 0}
    <SearchInput bind:value={searchTerm} placeholder={$_('artists.search_placeholder')} />
  {/if}

  {#if $artists.length === 0}
    <p class="empty">{$_('library.empty')}</p>
  {:else if filteredArtists.length === 0}
    <p class="empty">{$_('common.no_results')}</p>
  {:else}
    <div class="grid">
      {#each filteredArtists as artist (artist.id)}
        <button class="card" on:click={() => openArtist(artist)}>
          <div class="cover" class:empty={!coverArtSrc(artist.cover_art_path)}>
            {#if coverArtSrc(artist.cover_art_path)}
              <img src={coverArtSrc(artist.cover_art_path)} alt="" />
            {/if}
          </div>
          <strong class="title" title={artist.name}>{artist.name}</strong>
          <span class="subtitle">
            {$_('artists.track_count', { values: { count: artist.track_count } })}
          </span>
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
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 1.2rem;
  }
  .card {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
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
    border-radius: 50%;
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
  }
  .card:hover .title {
    color: var(--accent);
  }
</style>
