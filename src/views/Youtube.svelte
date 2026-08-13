<script lang="ts">
  import { onDestroy, onMount } from 'svelte'
  import { _ } from 'svelte-i18n'
  import {
    cancelYoutubeProbe,
    checkYoutubeTrackAvailability,
    deleteYoutubeTrack,
    downloadYoutubeTrack,
    getVideoTags,
    getYoutubePreviewUrl,
    getYoutubeTracks,
    probeYoutubeUrl,
    setVideoTags,
  } from '../lib/api/youtube'
  import { addTrackToPlaylist, getPlaylists } from '../lib/api/playlists'
  import { errorKeyFrom, isAppErrorPayload } from '../lib/errorMap'
  import { finishBackgroundTask, startBackgroundTask } from '../lib/stores/backgroundTasks'
  import { playFromQueue } from '../lib/stores/player'
  import { isVideoTrack } from '../lib/youtubeTrack'
  import Icon from '../lib/components/Icon.svelte'
  import TrackTable from '../lib/components/TrackTable.svelte'
  import type { TrackRowAction } from '../lib/components/TrackTable.svelte'
  import VideoPlayer from '../lib/components/VideoPlayer.svelte'
  import type { DownloadMode, PlaylistSummary, Track, YoutubeProbeResult, YoutubeVideoInfo } from '../lib/types'

  let url = ''
  let analyzing = false
  let errorKey: string | null = null
  let probeResult: YoutubeProbeResult | null = null
  let mode: DownloadMode = 'audio'
  let quality = 'best'
  let selectedEntries = new Set<string>()
  let downloadingIds = new Set<string>()
  let downloadedTracks: Track[] = []
  let activeVideo: { filePath: string; title: string } | null = null
  let verifyingIds = new Set<number>()
  let editingTagsFor: Track | null = null
  let tagsDraft = ''
  let audioEl: HTMLAudioElement
  let previewingId: string | null = null
  let previewLoadingId: string | null = null
  let downloadedSearchTerm = ''
  let addingToPlaylistFor: Track | null = null
  let playlistOptions: PlaylistSummary[] = []

  $: filteredDownloadedTracks = downloadedTracks.filter((t) =>
    t.title.toLowerCase().includes(downloadedSearchTerm.trim().toLowerCase()),
  )

  $: audioQualities = [
    { value: 'best', label: $_('youtube.quality_best') },
    { value: '320', label: '320 kbps' },
    { value: '256', label: '256 kbps' },
    { value: '192', label: '192 kbps' },
    { value: '128', label: '128 kbps' },
  ]
  $: videoQualities = [
    { value: 'best', label: $_('youtube.quality_best') },
    { value: '2160', label: '2160p' },
    { value: '1440', label: '1440p' },
    { value: '1080', label: '1080p' },
    { value: '720', label: '720p' },
    { value: '480', label: '480p' },
  ]
  $: qualityOptions = mode === 'audio' ? audioQualities : videoQualities

  function setMode(next: DownloadMode) {
    mode = next
    quality = 'best'
  }

  function formatDuration(seconds: number | null): string {
    if (seconds === null) return '—'
    const m = Math.floor(seconds / 60)
    const s = seconds % 60
    return `${m}:${s.toString().padStart(2, '0')}`
  }

  async function refreshDownloaded() {
    downloadedTracks = await getYoutubeTracks()
  }

  async function analyze() {
    const trimmed = url.trim()
    if (!trimmed) return
    analyzing = true
    errorKey = null
    probeResult = null
    try {
      const result = await probeYoutubeUrl(trimmed)
      probeResult = result
      if (result.kind === 'playlist') {
        selectedEntries = new Set(result.entries.map((e) => e.video_id))
      }
    } catch (err) {
      // Una cancelación explícita del usuario no es un error que haya que
      // mostrarle — solo se limpia el estado de "analizando".
      if (!isAppErrorPayload(err) || err.code !== 'ERR_YOUTUBE_CANCELLED') {
        errorKey = errorKeyFrom(err)
      }
    } finally {
      analyzing = false
    }
  }

  function cancelAnalysis() {
    void cancelYoutubeProbe()
  }

  function toggleEntry(videoId: string) {
    const next = new Set(selectedEntries)
    if (next.has(videoId)) next.delete(videoId)
    else next.add(videoId)
    selectedEntries = next
  }

  function selectAllEntries() {
    if (probeResult?.kind !== 'playlist') return
    selectedEntries = new Set(probeResult.entries.map((e) => e.video_id))
  }

  function deselectAllEntries() {
    selectedEntries = new Set()
  }

  /**
   * Preoír sin descargar: resuelve la URL directa del audio y la reproduce
   * en un `<audio>` nativo aparte del motor de audio principal — es
   * deliberadamente efímero (la URL expira en horas), así que no tiene
   * sentido guardarla ni pasar por la cola de reproducción.
   */
  async function togglePreview(videoId: string, sourceUrl: string) {
    if (previewingId === videoId) {
      audioEl.pause()
      previewingId = null
      return
    }
    previewLoadingId = videoId
    errorKey = null
    try {
      const streamUrl = await getYoutubePreviewUrl(sourceUrl)
      audioEl.src = streamUrl
      await audioEl.play()
      previewingId = videoId
    } catch (err) {
      errorKey = errorKeyFrom(err)
    } finally {
      previewLoadingId = null
    }
  }

  async function downloadOne(video: YoutubeVideoInfo, sourceUrl: string) {
    downloadingIds = new Set(downloadingIds).add(video.video_id)
    errorKey = null
    // Tarea global (no solo el estado local de `downloadingIds`): la
    // descarga sigue corriendo en el backend aunque el usuario se vaya de
    // esta vista, así que el indicador de la barra superior tiene que
    // poder mostrarla igual.
    const taskId = `youtube-download-${video.video_id}`
    startBackgroundTask({
      id: taskId,
      labelKey: 'youtube.downloading_task',
      labelValues: { title: video.title },
      progress: null,
    })
    try {
      await downloadYoutubeTrack(video, sourceUrl, mode, quality)
      await refreshDownloaded()
    } catch (err) {
      errorKey = errorKeyFrom(err)
    } finally {
      const next = new Set(downloadingIds)
      next.delete(video.video_id)
      downloadingIds = next
      finishBackgroundTask(taskId)
    }
  }

  function downloadSingle() {
    if (probeResult?.kind !== 'video') return
    void downloadOne(probeResult, url.trim())
  }

  async function downloadSelected() {
    if (probeResult?.kind !== 'playlist') return
    const entries = probeResult.entries.filter((e) => selectedEntries.has(e.video_id))
    // Secuencial a propósito: yt-dlp/ffmpeg ya son pesados por sí solos,
    // lanzar varios en paralelo no aporta nada salvo saturar CPU/red.
    for (const entry of entries) {
      await downloadOne(entry, `https://www.youtube.com/watch?v=${entry.video_id}`)
    }
  }

  async function handleDelete(track: Track) {
    await deleteYoutubeTrack(track.id).catch((err) => (errorKey = errorKeyFrom(err)))
    await refreshDownloaded()
  }

  function handlePlay(track: Track, index: number) {
    if (isVideoTrack(track)) {
      activeVideo = { filePath: track.file_path, title: track.title }
    } else {
      // `index` es la posición dentro de la tabla tal como se ve ahora
      // (filtrada por la búsqueda) — la cola tiene que armarse con esa
      // misma lista, no con `downloadedTracks` completo, o el índice
      // apuntaría a otra pista.
      void playFromQueue(filteredDownloadedTracks, index)
    }
  }

  /**
   * Le vuelve a preguntar a yt-dlp por esta pista puntual. Si confirma que
   * ya no está disponible (privado/eliminado), ofrece eliminarla de la
   * biblioteca — cualquier otro error (sin red, etc.) no implica eso, así
   * que solo se actúa sobre el código específico.
   */
  async function verifyAvailability(track: Track) {
    verifyingIds = new Set(verifyingIds).add(track.id)
    try {
      await checkYoutubeTrackAvailability(track.id)
    } catch (err) {
      if (isAppErrorPayload(err) && err.code === 'ERR_YOUTUBE_VIDEO_UNAVAILABLE') {
        if (confirm($_('youtube.confirm_remove_unavailable', { values: { title: track.title } }))) {
          await handleDelete(track)
        }
      } else {
        errorKey = errorKeyFrom(err)
      }
    } finally {
      const next = new Set(verifyingIds)
      next.delete(track.id)
      verifyingIds = next
    }
  }

  async function openTagEditor(track: Track) {
    if (!track.video_id) return
    editingTagsFor = track
    tagsDraft = (await getVideoTags(track.video_id).catch(() => [])).join(', ')
  }

  async function saveTags() {
    if (!editingTagsFor?.video_id) return
    const tags = tagsDraft
      .split(',')
      .map((t) => t.trim())
      .filter(Boolean)
    await setVideoTags(editingTagsFor.video_id, tags).catch((err) => (errorKey = errorKeyFrom(err)))
    editingTagsFor = null
  }

  async function openAddToPlaylist(track: Track) {
    addingToPlaylistFor = track
    errorKey = null
    try {
      playlistOptions = await getPlaylists()
    } catch (err) {
      errorKey = errorKeyFrom(err)
    }
  }

  async function addToPlaylist(playlistId: number) {
    if (!addingToPlaylistFor) return
    try {
      await addTrackToPlaylist(playlistId, 'youtube', addingToPlaylistFor.id)
    } catch (err) {
      errorKey = errorKeyFrom(err)
    } finally {
      addingToPlaylistFor = null
    }
  }

  function trackActions(track: Track): TrackRowAction[] {
    return [
      {
        icon: 'playlists',
        title: $_('youtube.add_to_playlist'),
        onClick: openAddToPlaylist,
      },
      {
        icon: 'tag',
        title: $_('youtube.edit_tags'),
        onClick: openTagEditor,
      },
      {
        icon: 'refresh',
        title: verifyingIds.has(track.id) ? $_('youtube.verifying') : $_('youtube.verify_availability'),
        onClick: verifyAvailability,
        disabled: verifyingIds.has(track.id),
      },
      {
        icon: 'trash',
        title: $_('common.remove'),
        onClick: handleDelete,
      },
    ]
  }

  onMount(() => {
    refreshDownloaded().catch(() => {})
  })

  // Si se sale de la vista mientras suena una vista previa, que no siga
  // sonando de fondo sin que se vea el botón de pausa en ningún lado.
  onDestroy(() => audioEl?.pause())
</script>

<section>
  <header>
    <h2>{$_('menu.youtube')}</h2>
  </header>

  <p class="disclaimer">{$_('youtube.disclaimer')}</p>

  <form class="url-form" on:submit|preventDefault={analyze}>
    <input type="text" placeholder={$_('youtube.url_placeholder')} bind:value={url} disabled={analyzing} />
    {#if analyzing}
      <span class="spinner" aria-hidden="true"></span>
      <span class="analyzing-text">{$_('youtube.analyzing')}</span>
      <button type="button" class="cancel-button" on:click={cancelAnalysis}>{$_('common.cancel')}</button>
    {:else}
      <button type="submit" disabled={!url.trim()}>{$_('youtube.analyze_button')}</button>
    {/if}
  </form>

  {#if errorKey}
    <p class="error">{$_(errorKey)}</p>
  {/if}

  {#if probeResult}
    <div class="mode-row">
      <div class="mode-toggle">
        <button class:active={mode === 'audio'} on:click={() => setMode('audio')}>
          {$_('youtube.mode_audio')}
        </button>
        <button class:active={mode === 'video'} on:click={() => setMode('video')}>
          {$_('youtube.mode_video')}
        </button>
      </div>
      <label class="quality">
        {$_('youtube.quality_label')}
        <select bind:value={quality}>
          {#each qualityOptions as option (option.value)}
            <option value={option.value}>{option.label}</option>
          {/each}
        </select>
      </label>
    </div>

    {#if probeResult.kind === 'video'}
      {@const currentVideo = probeResult}
      <div class="video-card">
        {#if probeResult.thumbnail_url}
          <img src={probeResult.thumbnail_url} alt="" />
        {/if}
        <div class="info">
          <strong title={probeResult.title}>{probeResult.title}</strong>
          <span class="meta">
            {probeResult.uploader ?? '—'} · {formatDuration(probeResult.duration_seconds)}
          </span>
        </div>
        <button
          class="preview-button"
          on:click={() => togglePreview(currentVideo.video_id, url.trim())}
          disabled={previewLoadingId === currentVideo.video_id}
          title={$_('youtube.preview')}
        >
          {#if previewLoadingId === currentVideo.video_id}
            <span class="spinner small" aria-hidden="true"></span>
          {:else}
            <Icon name={previewingId === currentVideo.video_id ? 'pause' : 'play'} size={14} />
          {/if}
        </button>
        <button
          on:click={downloadSingle}
          disabled={downloadingIds.has(probeResult.video_id)}
        >
          {downloadingIds.has(probeResult.video_id) ? $_('youtube.downloading') : $_('youtube.download_button')}
        </button>
      </div>
    {:else}
      <div class="playlist-header">
        <span>{$_('youtube.playlist_entries', { values: { count: probeResult.entries.length } })}</span>
        <div class="playlist-header-actions">
          <button class="select-toggle" on:click={selectedEntries.size > 0 ? deselectAllEntries : selectAllEntries}>
            {selectedEntries.size > 0 ? $_('youtube.deselect_all') : $_('youtube.select_all')}
          </button>
          <button on:click={downloadSelected} disabled={selectedEntries.size === 0}>
            {$_('youtube.download_selected_button', { values: { count: selectedEntries.size } })}
          </button>
        </div>
      </div>
      <ul class="entries">
        {#each probeResult.entries as entry (entry.video_id)}
          <li>
            <input
              type="checkbox"
              checked={selectedEntries.has(entry.video_id)}
              on:change={() => toggleEntry(entry.video_id)}
            />
            <button
              class="preview-button"
              on:click={() => togglePreview(entry.video_id, `https://www.youtube.com/watch?v=${entry.video_id}`)}
              disabled={previewLoadingId === entry.video_id}
              title={$_('youtube.preview')}
            >
              {#if previewLoadingId === entry.video_id}
                <span class="spinner small" aria-hidden="true"></span>
              {:else}
                <Icon name={previewingId === entry.video_id ? 'pause' : 'play'} size={12} />
              {/if}
            </button>
            {#if entry.thumbnail_url}
              <img src={entry.thumbnail_url} alt="" />
            {/if}
            <span class="title" title={entry.title}>{entry.title}</span>
            <span class="meta">{formatDuration(entry.duration_seconds)}</span>
            {#if downloadingIds.has(entry.video_id)}
              <span class="downloading">{$_('youtube.downloading')}</span>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  {/if}

  <h3 class="section-title">{$_('youtube.downloaded_section')}</h3>

  {#if editingTagsFor}
    <div class="tags-panel">
      <span>{$_('youtube.edit_tags')}: <strong>{editingTagsFor.title}</strong></span>
      <input type="text" placeholder={$_('playlists.tags_placeholder')} bind:value={tagsDraft} />
      <button on:click={saveTags}>{$_('common.save')}</button>
      <button on:click={() => (editingTagsFor = null)}>{$_('common.cancel')}</button>
    </div>
  {/if}

  {#if addingToPlaylistFor}
    <div class="tags-panel">
      <span>{$_('playlists.add_track_button')}: <strong>{addingToPlaylistFor.title}</strong></span>
      {#if playlistOptions.length === 0}
        <span class="meta">{$_('playlists.empty')}</span>
      {:else}
        <div class="playlist-picker">
          {#each playlistOptions as playlist (playlist.id)}
            <button on:click={() => addToPlaylist(playlist.id)}>{playlist.name}</button>
          {/each}
        </div>
      {/if}
      <button on:click={() => (addingToPlaylistFor = null)}>{$_('common.cancel')}</button>
    </div>
  {/if}

  {#if downloadedTracks.length > 0}
    <input
      type="text"
      class="downloaded-search"
      placeholder={$_('youtube.search_downloaded_placeholder')}
      bind:value={downloadedSearchTerm}
    />
  {/if}

  {#if downloadedTracks.length === 0}
    <p class="empty">{$_('youtube.empty')}</p>
  {:else if filteredDownloadedTracks.length === 0}
    <p class="empty">{$_('library.empty')}</p>
  {:else}
    <TrackTable tracks={filteredDownloadedTracks} onPlay={handlePlay} extraActions={trackActions} />
  {/if}

  <!-- svelte-ignore a11y-media-has-caption -->
  <audio bind:this={audioEl} on:ended={() => (previewingId = null)}></audio>
</section>

{#if activeVideo}
  <VideoPlayer
    filePath={activeVideo.filePath}
    title={activeVideo.title}
    onClose={() => (activeVideo = null)}
  />
{/if}

<style>
  section {
    padding: 1.5rem;
    width: 100%;
  }
  header {
    margin-bottom: 0.6rem;
  }
  .disclaimer {
    font-size: 0.82em;
    opacity: 0.65;
    margin: 0 0 1rem;
  }
  .url-form {
    display: flex;
    gap: 0.6rem;
    margin-bottom: 1rem;
  }
  .url-form input {
    flex-grow: 1;
    padding: 0.5rem 0.7rem;
  }
  .spinner {
    width: 16px;
    height: 16px;
    flex-shrink: 0;
    border-radius: 50%;
    border: 2px solid var(--border);
    border-top-color: var(--accent);
    animation: spin 0.7s linear infinite;
  }
  .spinner.small {
    width: 12px;
    height: 12px;
    border-width: 2px;
  }
  .preview-button {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    padding: 0;
    flex-shrink: 0;
    border-radius: 50%;
    background: var(--accent-bg);
    color: var(--accent);
    border: none;
  }
  .preview-button:disabled {
    opacity: 0.6;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .analyzing-text {
    font-size: 0.9em;
    opacity: 0.75;
    white-space: nowrap;
  }
  .cancel-button {
    color: #e5484d;
    border-color: #e5484d;
  }
  .error {
    color: #e5484d;
    margin-bottom: 1rem;
  }
  .mode-row {
    display: flex;
    align-items: center;
    gap: 1.2rem;
    margin-bottom: 1rem;
  }
  .mode-toggle {
    display: flex;
    gap: 0.3rem;
  }
  .mode-toggle button {
    padding: 0.35rem 0.8rem;
    border-radius: 6px;
    background: none;
    border: 1px solid var(--border);
    color: var(--text);
    cursor: pointer;
  }
  .mode-toggle button.active {
    background: var(--accent-bg);
    color: var(--accent);
    border-color: var(--accent);
  }
  .quality {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.9em;
  }
  .video-card {
    display: flex;
    align-items: center;
    gap: 1rem;
    padding: 0.8rem;
    border: 1px solid var(--border);
    border-radius: 8px;
    margin-bottom: 1.5rem;
  }
  .video-card img {
    width: 120px;
    height: 68px;
    object-fit: cover;
    border-radius: 5px;
    flex-shrink: 0;
  }
  .video-card .info {
    flex-grow: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }
  .video-card strong {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta {
    font-size: 0.82em;
    opacity: 0.65;
  }
  .playlist-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 0.6rem;
  }
  .playlist-header-actions {
    display: flex;
    gap: 0.6rem;
  }
  .select-toggle {
    background: none;
    border: 1px solid var(--border);
  }
  .entries {
    list-style: none;
    margin: 0 0 1.5rem;
    padding: 0;
    max-height: 320px;
    overflow-y: auto;
    border: 1px solid var(--border);
    border-radius: 8px;
  }
  .entries li {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.4rem 0.6rem;
    border-bottom: 1px solid var(--border);
  }
  .entries li:last-child {
    border-bottom: none;
  }
  .entries img {
    width: 48px;
    height: 27px;
    object-fit: cover;
    border-radius: 3px;
    flex-shrink: 0;
  }
  .entries .title {
    flex-grow: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .downloading {
    font-size: 0.8em;
    opacity: 0.7;
  }
  .section-title {
    margin: 0 0 0.6rem;
  }
  .tags-panel {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.6rem 0.8rem;
    border: 1px solid var(--border);
    border-radius: 8px;
    margin-bottom: 1rem;
    font-size: 0.9em;
  }
  .tags-panel input {
    flex-grow: 1;
    padding: 0.35rem 0.6rem;
  }
  .playlist-picker {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    flex-grow: 1;
  }
  .downloaded-search {
    width: 100%;
    max-width: 320px;
    padding: 0.4rem 0.6rem;
    margin-bottom: 0.8rem;
    box-sizing: border-box;
  }
  .empty {
    opacity: 0.7;
  }
</style>
