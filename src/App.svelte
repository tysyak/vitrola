<script lang="ts">
  import { _ } from 'svelte-i18n'
  import PlayerBar from './lib/components/PlayerBar.svelte'
  import { currentView } from './lib/stores/view'
  import { queue } from './lib/stores/queue'
  import Devices from './views/Devices.svelte'
  import Library from './views/Library.svelte'
  import QueueView from './views/Queue.svelte'
  import Settings from './views/Settings.svelte'
</script>

<div class="app-root">
  <div class="shell">
    <nav>
      <h1>{$_('app.title')}</h1>
      <button class:active={$currentView === 'library'} on:click={() => currentView.set('library')}>
        {$_('menu.library')}
      </button>
      <button class:active={$currentView === 'devices'} on:click={() => currentView.set('devices')}>
        {$_('menu.devices')}
      </button>
      <button class:active={$currentView === 'queue'} on:click={() => currentView.set('queue')}>
        {$_('player.queue')} ({$queue.length})
      </button>
      <button class:active={$currentView === 'settings'} on:click={() => currentView.set('settings')}>
        {$_('menu.settings')}
      </button>
    </nav>

    <main>
      {#if $currentView === 'library'}
        <Library />
      {:else if $currentView === 'devices'}
        <Devices />
      {:else if $currentView === 'queue'}
        <QueueView />
      {:else}
        <Settings />
      {/if}
    </main>
  </div>

  <PlayerBar />
</div>

<style>
  .app-root {
    display: flex;
    flex-direction: column;
    width: 100%;
    min-height: 100svh;
  }

  .shell {
    display: flex;
    width: 100%;
    flex-grow: 1;
    min-height: 0;
  }

  nav {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    width: 200px;
    flex-shrink: 0;
    padding: 1.2rem 1rem;
    border-right: 1px solid var(--border);
  }

  nav h1 {
    font-size: 1.2rem;
    margin: 0 0 1rem;
  }

  nav button {
    text-align: left;
    background: none;
    border: none;
    padding: 0.5rem 0.6rem;
    border-radius: 6px;
    color: var(--text);
    cursor: pointer;
  }

  nav button.active {
    background: var(--accent-bg);
    color: var(--accent);
    font-weight: 600;
  }

  main {
    flex-grow: 1;
    min-width: 0;
    overflow-y: auto;
  }
</style>
