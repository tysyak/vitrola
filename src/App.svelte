<script lang="ts">
  import { _ } from 'svelte-i18n'
  import Icon from './lib/components/Icon.svelte'
  import Sidebar from './lib/components/Sidebar.svelte'
  import TopBar from './lib/components/TopBar.svelte'
  import { currentView } from './lib/stores/view'
  import AlbumDetail from './views/AlbumDetail.svelte'
  import Albums from './views/Albums.svelte'
  import ArtistDetail from './views/ArtistDetail.svelte'
  import Artists from './views/Artists.svelte'
  import Devices from './views/Devices.svelte'
  import Library from './views/Library.svelte'
  import Mpd from './views/Mpd.svelte'
  import QueueView from './views/Queue.svelte'
  import Settings from './views/Settings.svelte'
  import Youtube from './views/Youtube.svelte'
  import Playlists from './views/Playlists.svelte'
  import PlaylistDetail from './views/PlaylistDetail.svelte'

  // Umbral en píxeles a partir del cual mostrar el botón — evita que
  // aparezca por un scroll mínimo apenas perceptible.
  const SCROLL_TOP_THRESHOLD = 400

  let mainEl: HTMLElement
  let showScrollTop = false

  function handleScroll() {
    showScrollTop = mainEl.scrollTop > SCROLL_TOP_THRESHOLD
  }

  function scrollToTop() {
    mainEl.scrollTo({ top: 0, behavior: 'smooth' })
  }

  // Cada vista comparte el mismo <main> que scrollea; sin este reset, pasar
  // de una lista larga (scrolleada) a otra vista arranca a mitad de camino
  // en vez de arriba, y el botón queda visible sobre contenido que todavía
  // no se scrolleó.
  $: if (mainEl) {
    $currentView
    mainEl.scrollTop = 0
    showScrollTop = false
  }
</script>

<div class="app-root">
  <Sidebar />

  <div class="shell">
    <TopBar />

    <main bind:this={mainEl} on:scroll={handleScroll}>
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
      {:else if $currentView === 'mpd'}
        <Mpd />
      {:else}
        <Settings />
      {/if}
    </main>

    {#if showScrollTop}
      <button class="scroll-top" on:click={scrollToTop} aria-label={$_('common.scroll_to_top')} title={$_('common.scroll_to_top')}>
        <Icon name="arrow-up" />
      </button>
    {/if}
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

  .scroll-top {
    position: fixed;
    right: 1.6rem;
    bottom: 1.6rem;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 42px;
    height: 42px;
    border-radius: 50%;
    border: 1px solid var(--border);
    background: var(--sidebar-bg);
    color: var(--text);
    cursor: pointer;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.25);
  }

  .scroll-top:hover {
    background: var(--accent-bg);
    color: var(--accent);
  }
</style>
