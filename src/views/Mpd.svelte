<script lang="ts">
  import { onMount } from 'svelte'
  import { _ } from 'svelte-i18n'
  import { ensureMpdConnected, getMpdConfig } from '../lib/api/mpd'
  import Icon from '../lib/components/Icon.svelte'
  import MpdAlbumsTab from '../lib/components/MpdAlbumsTab.svelte'
  import MpdArt from '../lib/components/MpdArt.svelte'
  import MpdArtistsTab from '../lib/components/MpdArtistsTab.svelte'
  import MpdSearchTab from '../lib/components/MpdSearchTab.svelte'
  import MpdSongRow from '../lib/components/MpdSongRow.svelte'
  import { errorKeyFrom } from '../lib/errorMap'
  import {
    clearQueue,
    disconnect,
    mpdConnectionState,
    mpdCurrentSong,
    mpdQueue,
    mpdStatus,
    next,
    playId,
    previous,
    refreshAll,
    removeFromQueue,
    saveConfig,
    seek,
    setVolume,
    shuffleLibrary,
    stop,
    toggleRandom,
    toggleRepeat,
    togglePause,
  } from '../lib/stores/mpd'
  import type { MpdSong } from '../lib/types'

  let host = ''
  let port = 6600
  let password = ''
  let hasStoredPassword = false
  let errorKey: string | null = null
  let saving = false

  /**
   * Colas reales pueden tener miles de canciones (`playlistinfo` sin
   * límite) — montar esa cantidad de `MpdSongRow`/`MpdArt` de una sola vez
   * congela la interfaz (cada fila dispara su propio pedido de carátula).
   * Paginado real en vez de ventana fija + todo-o-nada: `currentPage`
   * solo se resetea a la página de la canción sonando cuando cambia el
   * TAMAÑO de la cola (carga inicial, se agregó/quitó algo) — no en cada
   * avance de canción, para no interrumpir al usuario si está navegando
   * otra página a propósito.
   */
  const PAGE_SIZE = 100
  let currentPage = 0
  let lastQueueLength = -1

  function formatDuration(seconds: number | null): string {
    if (seconds === null) return '—'
    const m = Math.floor(seconds / 60)
    const s = Math.floor(seconds % 60)
    return `${m}:${s.toString().padStart(2, '0')}`
  }

  function songLabel(song: MpdSong): string {
    return song.title ?? song.file
  }

  async function guarded(action: () => Promise<void>) {
    errorKey = null
    try {
      await action()
    } catch (err) {
      errorKey = errorKeyFrom(err)
    }
  }

  async function loadConfig() {
    const config = await getMpdConfig()
    host = config.host ?? ''
    port = config.port ?? 6600
    hasStoredPassword = config.has_password
  }

  async function handleSave() {
    saving = true
    await guarded(async () => {
      await saveConfig(host, port, password === '' ? null : password)
      password = ''
      await loadConfig()
    })
    saving = false
  }

  function handleDisconnect() {
    void guarded(async () => {
      await disconnect()
      await loadConfig()
    })
  }

  function handleClearQueue() {
    if (!confirm($_('mpd.queue.clear_confirm'))) return
    void guarded(() => clearQueue())
  }

  function handleShuffleLibrary() {
    if (!confirm($_('mpd.queue.shuffle_library_confirm'))) return
    void guarded(() => shuffleLibrary())
  }

  function handleSeekInput(event: Event) {
    const value = Number((event.currentTarget as HTMLInputElement).value)
    void guarded(() => seek(value))
  }

  function handleVolumeInput(event: Event) {
    const value = Number((event.currentTarget as HTMLInputElement).value)
    void guarded(() => setVolume(value))
  }

  onMount(() => {
    void loadConfig()
    void ensureMpdConnected().then(refreshAll)
  })

  type MpdTab = 'player' | 'albums' | 'artists' | 'search'
  let activeTab: MpdTab = 'player'

  $: isConnected = $mpdConnectionState === 'Connected'
  $: currentSongId = $mpdStatus?.song_id ?? null

  $: currentQueueIndex = $mpdQueue.findIndex((song) => song.id !== null && song.id === currentSongId)
  $: if ($mpdQueue.length !== lastQueueLength) {
    lastQueueLength = $mpdQueue.length
    currentPage = currentQueueIndex >= 0 ? Math.floor(currentQueueIndex / PAGE_SIZE) : 0
  }
  $: totalPages = Math.max(1, Math.ceil($mpdQueue.length / PAGE_SIZE))
  $: visibleQueue = $mpdQueue.slice(currentPage * PAGE_SIZE, (currentPage + 1) * PAGE_SIZE)

  function jumpToCurrentPage() {
    if (currentQueueIndex >= 0) currentPage = Math.floor(currentQueueIndex / PAGE_SIZE)
  }
</script>

<section>
  <h2>{$_('mpd.title')}</h2>

  {#if errorKey}
    <p class="error">{$_(errorKey)}</p>
  {/if}

  <fieldset class="connection-fieldset">
    <legend>{$_('mpd.connection.title')}</legend>
    <div class="status-row">
      <span
        class="status-dot"
        class:connected={isConnected}
        class:connecting={$mpdConnectionState === 'Connecting'}
      ></span>
      <span>
        {#if isConnected}
          {$_('mpd.status.connected')}
        {:else if $mpdConnectionState === 'Connecting'}
          {$_('mpd.status.connecting')}
        {:else}
          {$_('mpd.status.disconnected')}
        {/if}
      </span>
    </div>
    <label>
      {$_('mpd.connection.host_label')}
      <input type="text" bind:value={host} placeholder="localhost" />
    </label>
    <label>
      {$_('mpd.connection.port_label')}
      <input type="number" bind:value={port} min="1" max="65535" />
    </label>
    <label>
      {$_('mpd.connection.password_label')}
      <input
        type="password"
        bind:value={password}
        placeholder={hasStoredPassword ? $_('mpd.connection.password_placeholder') : ''}
      />
    </label>
    <div class="connection-actions">
      <button on:click={handleSave} disabled={saving || !host}>{$_('mpd.connection.save_button')}</button>
      <button on:click={handleDisconnect}>{$_('mpd.connection.disconnect_button')}</button>
    </div>
  </fieldset>

  {#if isConnected}
    <div class="tabs">
      <button class:active={activeTab === 'player'} on:click={() => (activeTab = 'player')}>
        {$_('mpd.tabs.player')}
      </button>
      <button class:active={activeTab === 'albums'} on:click={() => (activeTab = 'albums')}>
        {$_('menu.albums')}
      </button>
      <button class:active={activeTab === 'artists'} on:click={() => (activeTab = 'artists')}>
        {$_('menu.artists')}
      </button>
      <button class:active={activeTab === 'search'} on:click={() => (activeTab = 'search')}>
        {$_('mpd.tabs.search')}
      </button>
    </div>
  {/if}

  {#if isConnected && activeTab === 'albums'}
    <MpdAlbumsTab />
  {:else if isConnected && activeTab === 'artists'}
    <MpdArtistsTab />
  {:else if isConnected && activeTab === 'search'}
    <MpdSearchTab />
  {:else if isConnected}
    <fieldset class="transport-fieldset">
      <legend>{$_('mpd.title')}</legend>
      <div class="now-playing">
        {#if $mpdCurrentSong}
          <MpdArt uri={$mpdCurrentSong.file} size={44} />
          <span>{songLabel($mpdCurrentSong)}{#if $mpdCurrentSong.artist} — {$mpdCurrentSong.artist}{/if}</span>
        {:else}
          <span>{$_('player.nothing_playing')}</span>
        {/if}
      </div>

      <div class="transport-row">
        <button class="icon-button" on:click={() => guarded(previous)} title={$_('player.previous')}>
          <Icon name="previous" />
        </button>
        <button class="icon-button" on:click={() => guarded(togglePause)} title={$_('player.play')}>
          <Icon name={$mpdStatus?.state === 'Play' ? 'pause' : 'play'} />
        </button>
        <button class="icon-button" on:click={() => guarded(stop)} title={$_('player.stop')}>
          <Icon name="stop" />
        </button>
        <button class="icon-button" on:click={() => guarded(next)} title={$_('player.next')}>
          <Icon name="next" />
        </button>
        <button
          class="toggle-button"
          class:active={$mpdStatus?.random}
          on:click={() => guarded(toggleRandom)}
          title={$_('mpd.random')}
        >
          <Icon name="shuffle" size={16} />
        </button>
        <button
          class="toggle-button"
          class:active={$mpdStatus?.repeat}
          on:click={() => guarded(toggleRepeat)}
          title={$_('mpd.repeat')}
        >
          <Icon name="repeat" size={16} />
        </button>
      </div>

      <label class="range-row">
        {$_('player.volume')}
        <input
          type="range"
          min="0"
          max="100"
          value={$mpdStatus?.volume ?? 0}
          on:change={handleVolumeInput}
        />
      </label>

      {#if $mpdStatus?.duration}
        <label class="range-row">
          {formatDuration($mpdStatus.elapsed ?? 0)} / {formatDuration($mpdStatus.duration)}
          <input
            type="range"
            min="0"
            max={$mpdStatus.duration}
            value={$mpdStatus.elapsed ?? 0}
            on:change={handleSeekInput}
          />
        </label>
      {/if}
    </fieldset>

    <section class="queue-section">
      <header>
        <h3>{$_('player.queue')} ({$mpdQueue.length})</h3>
        <div class="queue-actions">
          <button on:click={handleShuffleLibrary}>{$_('mpd.queue.shuffle_library')}</button>
          {#if $mpdQueue.length > 0}
            <button class="icon-button" on:click={handleClearQueue} title={$_('mpd.queue.clear')}>
              <Icon name="trash" size={16} />
            </button>
          {/if}
        </div>
      </header>
      {#if $mpdQueue.length === 0}
        <p class="empty">{$_('mpd.queue.empty')}</p>
      {:else}
        {#if totalPages > 1}
          <p class="queue-note">
            <button disabled={currentPage === 0} on:click={() => currentPage--}>
              {$_('mpd.queue.prev_page')}
            </button>
            {$_('mpd.queue.page', { values: { current: currentPage + 1, total: totalPages } })}
            <button disabled={currentPage >= totalPages - 1} on:click={() => currentPage++}>
              {$_('mpd.queue.next_page')}
            </button>
            {#if currentQueueIndex >= 0 && Math.floor(currentQueueIndex / PAGE_SIZE) !== currentPage}
              <button on:click={jumpToCurrentPage}>{$_('mpd.queue.jump_to_current')}</button>
            {/if}
          </p>
        {/if}
        <ul>
          {#each visibleQueue as song (song.id ?? song.file)}
            <MpdSongRow
              {song}
              active={song.id !== null && song.id === currentSongId}
              onPlay={song.id !== null ? () => guarded(() => playId(song.id ?? 0)) : null}
              onRemove={song.id !== null ? () => guarded(() => removeFromQueue(song.id ?? 0)) : null}
              removeTitle={$_('mpd.queue.remove')}
            />
          {/each}
        </ul>
      {/if}
    </section>
  {/if}
</section>

<style>
  section {
    padding: 1.5rem;
    width: 100%;
  }
  fieldset {
    border: 1px solid var(--border);
    border-radius: 8px;
    margin-bottom: 1rem;
    padding: 0.8rem 1rem;
  }
  .connection-fieldset,
  .transport-fieldset {
    max-width: 640px;
  }
  .tabs {
    display: flex;
    gap: 0.4rem;
    margin-bottom: 1rem;
    border-bottom: 1px solid var(--border);
  }
  .tabs button {
    background: none;
    border: none;
    padding: 0.5rem 0.9rem;
    color: var(--text);
    opacity: 0.7;
    cursor: pointer;
    border-bottom: 2px solid transparent;
  }
  .tabs button:hover {
    opacity: 1;
  }
  .tabs button.active {
    opacity: 1;
    color: var(--accent);
    border-bottom-color: var(--accent);
    font-weight: 600;
  }
  label {
    display: block;
    margin-bottom: 0.6rem;
    font-size: 0.9em;
  }
  input[type='text'],
  input[type='number'],
  input[type='password'] {
    display: block;
    width: 100%;
    margin-top: 0.2rem;
    padding: 0.35rem 0.5rem;
    box-sizing: border-box;
  }
  .status-row {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    margin-bottom: 0.8rem;
    font-size: 0.9em;
  }
  .status-dot {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: #e5484d;
    flex-shrink: 0;
  }
  .status-dot.connecting {
    background: #e5a244;
  }
  .status-dot.connected {
    background: #2fb344;
  }
  .connection-actions {
    display: flex;
    gap: 0.5rem;
    margin-top: 0.4rem;
  }
  .now-playing {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    margin: 0 0 0.6rem;
    font-weight: 600;
  }
  .transport-row {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    flex-wrap: wrap;
    margin-bottom: 0.8rem;
  }
  .icon-button {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 34px;
    height: 34px;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: none;
    color: var(--text);
    cursor: pointer;
  }
  .icon-button:hover {
    background: var(--hover-bg);
    color: var(--accent);
  }
  .toggle-button {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 34px;
    height: 34px;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: none;
    color: var(--text);
    cursor: pointer;
  }
  .toggle-button.active {
    background: var(--accent-bg);
    color: var(--accent);
    border-color: var(--accent);
  }
  .range-row {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    font-size: 0.8em;
    white-space: nowrap;
  }
  .range-row input {
    flex-grow: 1;
    margin-top: 0;
  }
  .queue-section {
    padding: 0;
    max-width: none;
  }
  .queue-section header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 0.6rem;
  }
  .queue-actions {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
  ul {
    list-style: none;
    margin: 0 0 1rem;
    padding: 0;
  }
  .empty {
    opacity: 0.7;
  }
  .queue-note {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    font-size: 0.82em;
    opacity: 0.75;
    margin: 0 0 0.6rem;
  }
  .error {
    color: #e5484d;
  }
</style>
