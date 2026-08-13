<script lang="ts">
  import { _ } from 'svelte-i18n'
  import { currentView, selectedPlaylist } from '../lib/stores/view'
  import {
    addTrackToPlaylist,
    deletePlaylist,
    getPlaylistItems,
    removePlaylistItem,
    reorderPlaylistItems,
    setPlaylistTags,
  } from '../lib/api/playlists'
  import { getTracks } from '../lib/api/importer'
  import { getYoutubeTracks } from '../lib/api/youtube'
  import { errorKeyFrom } from '../lib/errorMap'
  import { playFromQueue } from '../lib/stores/player'
  import { isVideoTrack } from '../lib/youtubeTrack'
  import Icon from '../lib/components/Icon.svelte'
  import VideoPlayer from '../lib/components/VideoPlayer.svelte'
  import type { PlaylistItemTrack, Track, TrackOrigin } from '../lib/types'

  let items: PlaylistItemTrack[] = []
  let errorKey: string | null = null
  let editingTags = false
  let tagsInput = ''
  let addingTrack = false
  let addSource: TrackOrigin = 'local'
  let searchTerm = ''
  let localTracks: Track[] = []
  let youtubeTracks: Track[] = []
  let activeVideo: { filePath: string; title: string } | null = null

  $: playlistId = $selectedPlaylist?.id ?? null

  async function refresh() {
    if (playlistId === null) return
    items = await getPlaylistItems(playlistId)
  }

  $: if (playlistId !== null) {
    refresh().catch((err) => (errorKey = errorKeyFrom(err)))
  }

  function formatDuration(seconds: number | null): string {
    if (seconds === null) return '—'
    const m = Math.floor(seconds / 60)
    const s = seconds % 60
    return `${m}:${s.toString().padStart(2, '0')}`
  }

  async function playAll() {
    // Un video de YouTube no puede sonar por el motor de audio (module 5
    // es audio-only, ver VideoPlayer.svelte): se omite de la cola en vez de
    // intentar decodificarlo como si fuera audio.
    const playable = items.map((i) => i.track).filter((t) => !isVideoTrack(t))
    if (playable.length > 0) await playFromQueue(playable, 0)
  }

  function playItem(item: PlaylistItemTrack) {
    if (isVideoTrack(item.track)) {
      activeVideo = { filePath: item.track.file_path, title: item.track.title }
      return
    }
    const playable = items.map((i) => i.track).filter((t) => !isVideoTrack(t))
    const index = playable.findIndex((t) => t.id === item.track.id && t.origin === item.track.origin)
    void playFromQueue(playable, index === -1 ? 0 : index)
  }

  async function handleRemove(itemId: number) {
    await removePlaylistItem(itemId)
    await refresh()
  }

  async function move(index: number, direction: -1 | 1) {
    const target = index + direction
    if (target < 0 || target >= items.length) return
    const reordered = [...items]
    const [moved] = reordered.splice(index, 1)
    reordered.splice(target, 0, moved)
    items = reordered
    await reorderPlaylistItems(reordered.map((i) => i.item_id))
  }

  function startEditingTags() {
    tagsInput = $selectedPlaylist?.tags.join(', ') ?? ''
    editingTags = true
  }

  async function saveTags() {
    if (playlistId === null) return
    const tags = tagsInput
      .split(',')
      .map((t) => t.trim())
      .filter(Boolean)
    await setPlaylistTags(playlistId, tags)
    selectedPlaylist.update((p) => (p ? { ...p, tags } : p))
    editingTags = false
  }

  async function openAddTrack() {
    addingTrack = true
    if (localTracks.length === 0) localTracks = await getTracks().catch(() => [])
    if (youtubeTracks.length === 0) youtubeTracks = await getYoutubeTracks().catch(() => [])
  }

  async function handleAdd(track: Track) {
    if (playlistId === null) return
    await addTrackToPlaylist(playlistId, track.origin, track.id)
    await refresh()
  }

  async function handleDeletePlaylist() {
    if (playlistId === null) return
    if (!confirm($_('playlists.confirm_delete'))) return
    await deletePlaylist(playlistId)
    currentView.set('playlists')
  }

  $: candidates = addSource === 'local' ? localTracks : youtubeTracks
  $: filteredCandidates = candidates.filter((t) => t.title.toLowerCase().includes(searchTerm.toLowerCase()))
</script>

<section>
  <button class="back" on:click={() => currentView.set('playlists')}>← {$_('common.back')}</button>

  {#if $selectedPlaylist}
    <header>
      <div class="title-row">
        <h2>{$selectedPlaylist.name}</h2>
        <button class="delete" on:click={handleDeletePlaylist}>
          <Icon name="trash" size={14} />
          {$_('playlists.delete_playlist')}
        </button>
      </div>

      {#if editingTags}
        <div class="tags-edit">
          <input type="text" placeholder={$_('playlists.tags_placeholder')} bind:value={tagsInput} />
          <button on:click={saveTags}>{$_('common.save')}</button>
          <button on:click={() => (editingTags = false)}>{$_('common.cancel')}</button>
        </div>
      {:else}
        <button class="tags-row" on:click={startEditingTags}>
          {#each $selectedPlaylist.tags as tag (tag)}
            <span class="tag">{tag}</span>
          {/each}
          <span class="edit-tags-hint">{$_('playlists.tags_label')}</span>
        </button>
      {/if}

      <div class="actions">
        <button on:click={playAll} disabled={items.length === 0}>{$_('playlists.play_all')}</button>
        <button on:click={openAddTrack}>{$_('playlists.add_track_button')}</button>
      </div>
    </header>
  {/if}

  {#if errorKey}
    <p class="error">{$_(errorKey)}</p>
  {/if}

  {#if addingTrack}
    <div class="add-panel">
      <div class="add-source">
        <button class:active={addSource === 'local'} on:click={() => (addSource = 'local')}>
          {$_('playlists.add_from_library')}
        </button>
        <button class:active={addSource === 'youtube'} on:click={() => (addSource = 'youtube')}>
          {$_('playlists.add_from_youtube')}
        </button>
        <button class="close" on:click={() => (addingTrack = false)}>{$_('common.close')}</button>
      </div>
      <input type="text" placeholder={$_('library.column_title')} bind:value={searchTerm} />
      <ul class="candidates">
        {#each filteredCandidates as track (`${track.origin}-${track.id}`)}
          <li>
            <span class="title" title={track.title}>{track.title}</span>
            <span class="meta">{track.artist_name ?? '—'}</span>
            <button on:click={() => handleAdd(track)}>{$_('common.add')}</button>
          </li>
        {/each}
      </ul>
    </div>
  {/if}

  {#if items.length === 0}
    <p class="empty">{$_('library.empty')}</p>
  {:else}
    <ul class="items">
      {#each items as item, i (item.item_id)}
        <li>
          <span class="index">{i + 1}</span>
          <button class="track-button" on:click={() => playItem(item)}>
            {item.track.title}
          </button>
          <span class="origin-badge">{item.track.origin === 'youtube' ? 'YT' : $_('menu.library_section')}</span>
          <span class="meta">{formatDuration(item.track.duration_seconds)}</span>
          <button class="icon-button" disabled={i === 0} on:click={() => move(i, -1)} title={$_('common.move_up')}>
            ↑
          </button>
          <button
            class="icon-button"
            disabled={i === items.length - 1}
            on:click={() => move(i, 1)}
            title={$_('common.move_down')}
          >
            ↓
          </button>
          <button class="icon-button" on:click={() => handleRemove(item.item_id)} title={$_('common.remove')}>
            <Icon name="trash" size={13} />
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</section>

{#if activeVideo}
  <VideoPlayer filePath={activeVideo.filePath} title={activeVideo.title} onClose={() => (activeVideo = null)} />
{/if}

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
    margin-bottom: 1.2rem;
  }
  .title-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 0.4rem;
  }
  .title-row h2 {
    margin: 0;
  }
  .delete {
    display: flex;
    align-items: center;
    gap: 0.3rem;
    background: none;
    border: none;
    color: var(--text);
    opacity: 0.65;
    cursor: pointer;
  }
  .delete:hover {
    opacity: 1;
    color: #e5484d;
  }
  .tags-row {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    background: none;
    border: none;
    padding: 0;
    cursor: pointer;
    margin-bottom: 0.8rem;
  }
  .tag {
    font-size: 0.78em;
    padding: 0.1rem 0.55rem;
    border-radius: 999px;
    background: var(--accent-bg);
    color: var(--accent);
  }
  .edit-tags-hint {
    font-size: 0.78em;
    opacity: 0.5;
    text-decoration: underline;
  }
  .tags-edit {
    display: flex;
    gap: 0.5rem;
    margin-bottom: 0.8rem;
  }
  .actions {
    display: flex;
    gap: 0.6rem;
  }
  .error {
    color: #e5484d;
    margin-bottom: 1rem;
  }
  .add-panel {
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.8rem;
    margin-bottom: 1.2rem;
  }
  .add-source {
    display: flex;
    gap: 0.5rem;
    margin-bottom: 0.6rem;
  }
  .add-source button.active {
    background: var(--accent-bg);
    color: var(--accent);
  }
  .add-source .close {
    margin-left: auto;
  }
  .add-panel input {
    width: 100%;
    padding: 0.4rem 0.6rem;
    margin-bottom: 0.6rem;
    box-sizing: border-box;
  }
  ul.candidates {
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: 220px;
    overflow-y: auto;
  }
  ul.candidates li {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.3rem 0;
    border-bottom: 1px solid var(--border);
  }
  ul.candidates .title {
    flex-grow: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  ul.items {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  ul.items li {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.4rem 0.6rem;
    border-bottom: 1px solid var(--border);
  }
  .index {
    opacity: 0.5;
    font-size: 0.85em;
    min-width: 1.5em;
    text-align: right;
  }
  .track-button {
    flex-grow: 1;
    min-width: 0;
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
  .origin-badge {
    font-size: 0.7em;
    padding: 0.05rem 0.4rem;
    border-radius: 999px;
    background: var(--accent-bg);
    color: var(--accent);
    flex-shrink: 0;
  }
  .meta {
    font-size: 0.82em;
    opacity: 0.65;
    flex-shrink: 0;
  }
  .icon-button {
    background: none;
    border: none;
    color: var(--text);
    opacity: 0.65;
    cursor: pointer;
    padding: 0.2rem 0.4rem;
    flex-shrink: 0;
  }
  .icon-button:disabled {
    opacity: 0.25;
    cursor: default;
  }
  .icon-button:hover:not(:disabled) {
    opacity: 1;
    color: var(--accent);
  }
  .empty {
    opacity: 0.7;
  }
</style>
