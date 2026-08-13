<script lang="ts">
  import Sidebar from './lib/components/Sidebar.svelte'
  import TopBar from './lib/components/TopBar.svelte'
  import { currentView } from './lib/stores/view'
  import AlbumDetail from './views/AlbumDetail.svelte'
  import Albums from './views/Albums.svelte'
  import ArtistDetail from './views/ArtistDetail.svelte'
  import Artists from './views/Artists.svelte'
  import Devices from './views/Devices.svelte'
  import Library from './views/Library.svelte'
  import QueueView from './views/Queue.svelte'
  import Settings from './views/Settings.svelte'
  import Youtube from './views/Youtube.svelte'
  import Playlists from './views/Playlists.svelte'
  import PlaylistDetail from './views/PlaylistDetail.svelte'
</script>

<div class="app-root">
  <Sidebar />

  <div class="shell">
    <TopBar />

    <main>
      {#if $currentView === 'library'}
        <Library />
      {:else if $currentView === 'albums'}
        <Albums />
      {:else if $currentView === 'album-detail'}
        <AlbumDetail />
      {:else if $currentView === 'artists'}
        <Artists />
      {:else if $currentView === 'artist-detail'}
        <ArtistDetail />
      {:else if $currentView === 'devices'}
        <Devices />
      {:else if $currentView === 'queue'}
        <QueueView />
      {:else if $currentView === 'youtube'}
        <Youtube />
      {:else if $currentView === 'playlists'}
        <Playlists />
      {:else if $currentView === 'playlist-detail'}
        <PlaylistDetail />
      {:else}
        <Settings />
      {/if}
    </main>
  </div>
</div>

<style>
  .app-root {
    display: flex;
    width: 100%;
    height: 100%;
    min-height: 0;
  }

  .shell {
    display: flex;
    flex-direction: column;
    flex-grow: 1;
    min-width: 0;
    min-height: 0;
  }

  main {
    flex-grow: 1;
    min-width: 0;
    min-height: 0;
    overflow-y: auto;
  }
</style>
