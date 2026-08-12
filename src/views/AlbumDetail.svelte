<script lang="ts">
  import { _ } from 'svelte-i18n'
  import { getTracksByAlbum } from '../lib/api/importer'
  import { selectedAlbum, currentView } from '../lib/stores/view'
  import { coverArtSrc } from '../lib/coverArt'
  import TrackTable from '../lib/components/TrackTable.svelte'
  import type { Track } from '../lib/types'

  let albumTracks: Track[] = []

  // El álbum seleccionado puede cambiar (otra tarjeta) mientras esta vista
  // ya está montada, así que se refetch reactivamente en vez de solo en
  // onMount.
  $: if ($selectedAlbum !== null) {
    getTracksByAlbum($selectedAlbum.title)
      .then((result) => (albumTracks = result))
      .catch(() => (albumTracks = []))
  }

  $: cover = coverArtSrc($selectedAlbum?.cover_art_path)
  $: artists = $selectedAlbum?.artist_names.join(', ') ?? ''
</script>

<section>
  <button class="back" on:click={() => currentView.set('albums')}>← {$_('common.back')}</button>

  {#if $selectedAlbum}
    <header>
      <div class="cover" class:empty={!cover}>
        {#if cover}
          <img src={cover} alt="" />
        {/if}
      </div>
      <div class="info">
        <h2>{$selectedAlbum.title}</h2>
        <p>{artists || '—'}</p>
      </div>
    </header>
  {/if}

  <TrackTable tracks={albumTracks} showAlbumColumn={false} />
</section>

<style>
  section {
    padding: 1.5rem;
    width: 100%;
  }
  .back {
    background: none;
    border: none;
    color: var(--text);
    cursor: pointer;
    padding: 0.3rem 0;
    margin-bottom: 1rem;
    font-size: 0.9em;
    opacity: 0.75;
  }
  .back:hover {
    opacity: 1;
    color: var(--accent);
  }
  header {
    display: flex;
    align-items: center;
    gap: 1.2rem;
    margin-bottom: 1.5rem;
  }
  .cover {
    width: 120px;
    height: 120px;
    flex-shrink: 0;
    border-radius: 8px;
    background: var(--accent-bg);
    overflow: hidden;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.15);
  }
  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .info h2 {
    margin: 0 0 0.2rem;
  }
  .info p {
    margin: 0;
    opacity: 0.7;
  }
</style>
