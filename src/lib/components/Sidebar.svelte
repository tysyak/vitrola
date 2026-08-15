<script lang="ts">
  import { _ } from 'svelte-i18n'
  import Icon from './Icon.svelte'
  import { currentView, type ViewName } from '../stores/view'
  import { queue } from '../stores/queue'
  import { backgroundTasks } from '../stores/backgroundTasks'

  function isActive(...names: ViewName[]) {
    return names.includes($currentView)
  }

  function go(name: ViewName) {
    currentView.set(name)
  }

  $: backgroundTasksLabel =
    $backgroundTasks.length === 1
      ? $_($backgroundTasks[0].labelKey, { values: $backgroundTasks[0].labelValues })
      : $_('common.background_tasks_count', { values: { count: $backgroundTasks.length } })
  $: backgroundTasksTitle = $backgroundTasks
    .map((t) => $_(t.labelKey, { values: t.labelValues }))
    .join('\n')
</script>

<nav>
  <img src="/favicon.svg" alt={$_('app.title')} class="logo" />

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
    <button class:active={isActive('mpd')} on:click={() => go('mpd')}>
      <Icon name="mpd-remote" />
      {$_('menu.mpd')}
    </button>
  </div>

  <div class="spacer"></div>

  <button class:active={isActive('settings')} on:click={() => go('settings')}>
    <Icon name="settings" />
    {$_('menu.settings')}
  </button>

  {#if $backgroundTasks.length > 0}
    <div class="background-tasks" title={backgroundTasksTitle}>
      <span class="spinner" aria-hidden="true"></span>
      <span class="background-tasks-text">{backgroundTasksLabel}</span>
    </div>
  {/if}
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

  .logo {
    display: block;
    height: 34px;
    width: auto;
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

  .background-tasks {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    margin-top: 0.6rem;
    padding: 0.45rem 0.6rem;
    border-radius: 7px;
    background: var(--accent-bg);
  }
  .background-tasks-text {
    font-size: 0.78rem;
    color: var(--accent);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .spinner {
    width: 12px;
    height: 12px;
    flex-shrink: 0;
    border-radius: 50%;
    border: 2px solid var(--border);
    border-top-color: var(--accent);
    animation: spin 0.7s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
