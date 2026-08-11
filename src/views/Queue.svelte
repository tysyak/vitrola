<script lang="ts">
  import { _ } from 'svelte-i18n'
  import { playQueueIndex } from '../lib/stores/player'
  import { clearQueue, queue, queueIndex, removeFromQueue } from '../lib/stores/queue'
</script>

<section>
  <header>
    <h2>{$_('player.queue')} ({$queue.length})</h2>
    {#if $queue.length > 0}
      <button on:click={() => clearQueue()}>{$_('player.queue_clear')}</button>
    {/if}
  </header>

  {#if $queue.length === 0}
    <p class="empty">{$_('player.queue_empty')}</p>
  {:else}
    <ul>
      {#each $queue as track, i (`${i}-${track.id}`)}
        <li class:active={i === $queueIndex}>
          <span class="index">{i + 1}</span>
          <button class="track-button" on:click={() => playQueueIndex(i)}>
            {track.title}
          </button>
          <span class="format">{track.format.toUpperCase()}</span>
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
</section>

<style>
  section {
    padding: 1.5rem;
    width: 100%;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 1rem;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    border-radius: 6px;
    padding: 0.4rem 0.6rem;
    border-bottom: 1px solid var(--border);
  }
  li.active {
    background: var(--accent-bg);
  }
  li.active .track-button {
    color: var(--accent);
    font-weight: 600;
  }
  .index {
    opacity: 0.5;
    font-size: 0.85em;
    min-width: 1.5em;
    text-align: right;
  }
  .track-button {
    flex-grow: 1;
    text-align: left;
    background: none;
    border: none;
    padding: 0.2rem;
    color: var(--text);
    cursor: pointer;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .format {
    opacity: 0.6;
    font-size: 0.8em;
  }
  .remove-button {
    background: none;
    border: none;
    color: var(--text);
    opacity: 0.6;
    cursor: pointer;
    padding: 0.2rem 0.5rem;
    font-size: 1.2em;
    line-height: 1;
  }
  .remove-button:hover {
    opacity: 1;
    color: #e5484d;
  }
  .empty {
    opacity: 0.7;
  }
</style>
