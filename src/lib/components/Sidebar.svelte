<script lang="ts">
  import { _ } from 'svelte-i18n'
  import Icon from './Icon.svelte'
  import { currentView, type ViewName } from '../stores/view'
  import { queue } from '../stores/queue'

  function isActive(...names: ViewName[]) {
    return names.includes($currentView)
  }

  function go(name: ViewName) {
    currentView.set(name)
  }
</script>

<nav>
  <h1>{$_('app.title')}</h1>

  <div class="group">
    <span class="group-label">{$_('menu.library_section')}</span>
    <button class:active={isActive('library')} on:click={() => go('library')}>
      <Icon name="songs" />
      {$_('menu.songs')}
    </button>
    <button class:active={isActive('albums', 'album-detail')} on:click={() => go('albums')}>
      <Icon name="albums" />
      {$_('menu.albums')}
    </button>
    <button class:active={isActive('artists', 'artist-detail')} on:click={() => go('artists')}>
      <Icon name="artists" />
      {$_('menu.artists')}
    </button>
  </div>

  <div class="group">
    <button class:active={isActive('playlists', 'playlist-detail')} on:click={() => go('playlists')}>
      <Icon name="playlists" />
      {$_('menu.playlists')}
    </button>
    <button class:active={isActive('youtube')} on:click={() => go('youtube')}>
      <Icon name="youtube" />
      {$_('menu.youtube')}
    </button>
  </div>

  <div class="group">
    <button class:active={isActive('queue')} on:click={() => go('queue')}>
      <Icon name="queue" />
      {$_('player.queue')}
      {#if $queue.length > 0}
        <span class="count">{$queue.length}</span>
      {/if}
    </button>
    <button class:active={isActive('devices')} on:click={() => go('devices')}>
      <Icon name="devices" />
      {$_('menu.devices')}
    </button>
  </div>

  <div class="spacer"></div>

  <button class:active={isActive('settings')} on:click={() => go('settings')}>
    <Icon name="settings" />
    {$_('menu.settings')}
  </button>
</nav>

<style>
  nav {
    display: flex;
    flex-direction: column;
    width: 220px;
    flex-shrink: 0;
    padding: 1rem 0.7rem;
    border-right: 1px solid var(--border);
    background: var(--sidebar-bg);
    height: 100%;
    min-height: 0;
    overflow-y: auto;
    box-sizing: border-box;
  }

  h1 {
    font-size: 1.15rem;
    margin: 0.3rem 0.6rem 1.1rem;
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: 0.1rem;
    margin-bottom: 1.2rem;
  }

  .group-label {
    font-size: 0.72rem;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    opacity: 0.55;
    padding: 0 0.6rem 0.35rem;
  }

  .spacer {
    flex-grow: 1;
  }

  nav button {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    text-align: left;
    background: none;
    border: none;
    padding: 0.45rem 0.6rem;
    border-radius: 7px;
    color: var(--text);
    cursor: pointer;
    font-size: 0.92rem;
  }

  nav button:hover {
    background: var(--hover-bg);
  }

  nav button.active {
    background: var(--accent-bg);
    color: var(--accent);
    font-weight: 600;
  }

  .count {
    margin-left: auto;
    font-size: 0.72rem;
    opacity: 0.65;
    font-weight: 400;
  }

  nav button.active .count {
    opacity: 1;
  }
</style>
