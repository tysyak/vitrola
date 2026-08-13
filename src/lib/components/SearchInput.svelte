<script lang="ts">
  import Icon from './Icon.svelte'

  export let value = ''
  export let placeholder = ''
</script>

<div class="search">
  <Icon name="search" size={16} />
  <input type="text" {placeholder} bind:value />
  {#if value}
    <button class="clear" on:click={() => (value = '')} aria-label={placeholder}>
      <Icon name="close" size={14} />
    </button>
  {/if}
</div>

<style>
  .search {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    width: 100%;
    max-width: 320px;
    padding: 0.4rem 0.6rem;
    margin-bottom: 1rem;
    border: 1px solid var(--border);
    border-radius: 8px;
    color: var(--text);
    opacity: 0.85;
  }
  .search:has(input:focus) {
    opacity: 1;
    border-color: var(--accent);
  }
  input {
    flex-grow: 1;
    border: none;
    background: none;
    padding: 0;
    color: var(--text);
    font-size: 0.9em;
  }
  input:focus {
    outline: none;
  }
  .clear {
    display: flex;
    background: none;
    border: none;
    padding: 0;
    cursor: pointer;
    color: var(--text);
    opacity: 0.6;
  }
  .clear:hover {
    opacity: 1;
  }
</style>
