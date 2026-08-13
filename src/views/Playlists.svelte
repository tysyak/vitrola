<script lang="ts">
  import { onMount } from 'svelte'
  import { _ } from 'svelte-i18n'
  import { createPlaylist, deletePlaylist, getPlaylists } from '../lib/api/playlists'
  import { errorKeyFrom } from '../lib/errorMap'
  import { openPlaylist } from '../lib/stores/view'
  import Icon from '../lib/components/Icon.svelte'
  import type { PlaylistSummary } from '../lib/types'

  let playlists: PlaylistSummary[] = []
  let errorKey: string | null = null
  let creating = false
  let newName = ''
  let newTags = ''

  async function refresh() {
    playlists = await getPlaylists()
  }

  async function handleCreate() {
    const name = newName.trim()
    if (!name) return
    errorKey = null
    try {
      await createPlaylist(
        name,
        newTags
          .split(',')
          .map((t) => t.trim())
          .filter(Boolean),
      )
      newName = ''
      newTags = ''
      creating = false
      await refresh()
    } catch (err) {
      errorKey = errorKeyFrom(err)
    }
  }

  async function handleDelete(playlist: PlaylistSummary, event: MouseEvent) {
    event.stopPropagation()
    if (!confirm($_('playlists.confirm_delete'))) return
    await deletePlaylist(playlist.id)
    await refresh()
  }

  onMount(() => {
    refresh().catch(() => {})
  })
</script>

<section>
  <header>
    <h2>{$_('menu.playlists')}</h2>
    <button on:click={() => (creating = !creating)}>{$_('playlists.create_button')}</button>
  </header>

  {#if errorKey}
    <p class="error">{$_(errorKey)}</p>
  {/if}

  {#if creating}
    <form class="create-form" on:submit|preventDefault={handleCreate}>
      <input type="text" placeholder={$_('playlists.name_placeholder')} bind:value={newName} required />
      <input type="text" placeholder={$_('playlists.tags_placeholder')} bind:value={newTags} />
      <button type="submit">{$_('common.save')}</button>
      <button type="button" on:click={() => (creating = false)}>{$_('common.cancel')}</button>
    </form>
  {/if}

  {#if playlists.length === 0}
    <p class="empty">{$_('playlists.empty')}</p>
  {:else}
    <ul>
      {#each playlists as playlist (playlist.id)}
        <li>
          <button class="row" on:click={() => openPlaylist(playlist)}>
            <strong>{playlist.name}</strong>
            <span class="count">{$_('playlists.item_count', { values: { count: playlist.item_count } })}</span>
            <div class="tags">
              {#each playlist.tags as tag (tag)}
                <span class="tag">{tag}</span>
              {/each}
            </div>
          </button>
          <button class="delete" on:click={(e) => handleDelete(playlist, e)} title={$_('playlists.delete_playlist')}>
            <Icon name="trash" size={14} />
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
  .error {
    color: #e5484d;
    margin-bottom: 1rem;
  }
  .create-form {
    display: flex;
    gap: 0.6rem;
    margin-bottom: 1.2rem;
  }
  .create-form input {
    padding: 0.45rem 0.7rem;
  }
  .create-form input:first-child {
    flex-grow: 1;
    max-width: 260px;
  }
  .create-form input:nth-child(2) {
    flex-grow: 2;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    border-bottom: 1px solid var(--border);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 0.8rem;
    flex-grow: 1;
    text-align: left;
    background: none;
    border: none;
    padding: 0.6rem;
    color: var(--text);
    cursor: pointer;
    min-width: 0;
  }
  .row:hover strong {
    color: var(--accent);
  }
  .row strong {
    min-width: 140px;
  }
  .count {
    font-size: 0.82em;
    opacity: 0.65;
    flex-shrink: 0;
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    min-width: 0;
  }
  .tag {
    font-size: 0.75em;
    padding: 0.1rem 0.5rem;
    border-radius: 999px;
    background: var(--accent-bg);
    color: var(--accent);
    white-space: nowrap;
  }
  .delete {
    background: none;
    border: none;
    color: var(--text);
    opacity: 0.6;
    cursor: pointer;
    padding: 0.5rem;
    flex-shrink: 0;
  }
  .delete:hover {
    opacity: 1;
    color: #e5484d;
  }
  .empty {
    opacity: 0.7;
  }
</style>
