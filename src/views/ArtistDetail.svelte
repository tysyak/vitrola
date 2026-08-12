<script lang="ts">
  import { _ } from 'svelte-i18n'
  import { getTracksByArtist } from '../lib/api/importer'
  import { selectedArtist, currentView } from '../lib/stores/view'
  import TrackTable from '../lib/components/TrackTable.svelte'
  import type { Track } from '../lib/types'

  let artistTracks: Track[] = []

  $: if ($selectedArtist !== null) {
    getTracksByArtist($selectedArtist.id)
      .then((result) => (artistTracks = result))
      .catch(() => (artistTracks = []))
  }
</script>

<section>
  <button class="back" on:click={() => currentView.set('artists')}>← {$_('common.back')}</button>

  {#if $selectedArtist}
    <header>
      <h2>{$selectedArtist.name}</h2>
    </header>
  {/if}

  <TrackTable tracks={artistTracks} showArtistColumn={false} />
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
    margin-bottom: 1rem;
  }
</style>
