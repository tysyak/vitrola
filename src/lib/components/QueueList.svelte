<script lang="ts">
  import { _ } from 'svelte-i18n'
  import { playQueueIndex } from '../stores/player'
  import { clearQueue, queue, queueIndex, removeFromQueue } from '../stores/queue'
</script>

<div class="queue-panel">
  <div class="header">
    <span>{$_('player.queue')} ({$queue.length})</span>
    {#if $queue.length > 0}
      <button on:click={() => clearQueue()}>{$_('player.queue_clear')}</button>
    {/if}
  </div>

  {#if $queue.length === 0}
    <p class="empty">{$_('player.queue_empty')}</p>
  {:else}
    <ul>
      {#each $queue as track, i (`${i}-${track.id}`)}
        <li class:active={i === $queueIndex}>
          <button class="track-button" on:click={() => playQueueIndex(i)}>
            {i + 1}. {track.title}
          </button>
          <button
            class="remove-button"
            on:click={() => removeFromQueue(i)}
            title={$_('player.queue_remove')}
          >
            ×
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .queue-panel {
    border-top: 1px solid var(--border);
    background: var(--bg);
    max-height: 260px;
    overflow-y: auto;
    padding: 0.6rem 1rem;
  }
  .header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 0.85em;
    opacity: 0.8;
    margin-bottom: 0.4rem;
  }
  .header button {
    font-size: 0.85em;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    border-radius: 6px;
    padding: 0.15rem 0.3rem;
  }
  li.active {
    background: var(--accent-bg);
  }
  li.active .track-button {
    color: var(--accent);
    font-weight: 600;
  }
  .track-button {
    flex-grow: 1;
    text-align: left;
    background: none;
    border: none;
    padding: 0.3rem 0.2rem;
    color: var(--text);
    cursor: pointer;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .remove-button {
    background: none;
    border: none;
    color: var(--text);
    opacity: 0.6;
    cursor: pointer;
    padding: 0.2rem 0.5rem;
    font-size: 1.1em;
    line-height: 1;
  }
  .remove-button:hover {
    opacity: 1;
    color: #e5484d;
  }
  .empty {
    opacity: 0.6;
    font-size: 0.9em;
    margin: 0.4rem 0;
  }
</style>
