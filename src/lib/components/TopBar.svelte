<script lang="ts">
  import { onMount } from 'svelte'
  import { _ } from 'svelte-i18n'
  import {
    currentTrack,
    playbackState,
    playNext,
    playPrevious,
    position,
    seekTo,
    setVolume,
    spectrum,
    stopTrack,
    togglePause,
    volume,
  } from '../stores/player'
  import {
    mpdCurrentSong,
    mpdStatus,
    next as mpdNext,
    previous as mpdPrevious,
    seek as mpdSeek,
    setVolume as mpdSetVolume,
    stop as mpdStop,
    togglePause as mpdTogglePause,
  } from '../stores/mpd'
  import { hasNextTrack, hasPreviousTrack } from '../stores/queue'
  import { coverArtSrc } from '../coverArt'
  import Icon from './Icon.svelte'
  import MpdArt from './MpdArt.svelte'

  let canvas: HTMLCanvasElement
  let ctx: CanvasRenderingContext2D | null = null
  // Mientras se arrastra la barra, la posición mostrada la manda el input
  // del usuario, no el sondeo del backend (si no, el drag "salta" cada
  // vez que llega una actualización de posición real).
  let seeking = false
  let seekValue = 0

  onMount(() => {
    // El <canvas> se renderiza siempre (ver template), nunca dentro de un
    // {#if}: si viviera solo dentro del bloque "hay pista sonando", en el
    // primer render (sin pista todavía) el elemento no existiría y
    // bind:this dejaría `canvas` en undefined, haciendo que esto reviente.
    ctx = canvas?.getContext('2d') ?? null
  })

  function draw(bars: number[]) {
    if (!ctx) return
    const { width, height } = canvas
    ctx.clearRect(0, 0, width, height)
    if (bars.length === 0) return

    const gap = 1.5
    const barWidth = (width - gap * (bars.length - 1)) / bars.length
    const accent =
      getComputedStyle(document.documentElement).getPropertyValue('--accent').trim() || '#aa3bff'

    bars.forEach((value, i) => {
      const barHeight = Math.max(1.5, value * height)
      const x = i * (barWidth + gap)
      ctx!.fillStyle = accent
      ctx!.fillRect(x, height - barHeight, barWidth, barHeight)
    })
  }

  // Se re-dibuja cada vez que el store cambia; mientras hay una pista
  // cargada, stores/player.ts lo actualiza a ~60fps vía
  // requestAnimationFrame sondeando get_audio_spectrum().
  $: draw($spectrum)

  function formatTime(seconds: number): string {
    if (!Number.isFinite(seconds) || seconds < 0) return '0:00'
    const m = Math.floor(seconds / 60)
    const s = Math.floor(seconds % 60)
    return `${m}:${s.toString().padStart(2, '0')}`
  }

  function handleSeekInput(event: Event) {
    seeking = true
    seekValue = Number((event.currentTarget as HTMLInputElement).value)
  }

  function handleSeekCommit(event: Event) {
    const value = Number((event.currentTarget as HTMLInputElement).value)
    seeking = false
    if (activeSource === 'mpd') void mpdSeek(value)
    else void seekTo(value)
  }

  $: cover = coverArtSrc($currentTrack?.cover_art_path)

  /**
   * Cuál de los dos reproductores manda en la barra global. Con la
   * exclusión mutua (stores/player.ts ↔ stores/mpd.ts) como mucho uno de
   * los dos suena a la vez; el que "perdió" queda pausado con su
   * pista/canción todavía puesta, así que se prioriza el que realmente
   * está sonando y recién después el que quedó cargado.
   */
  $: activeSource =
    $playbackState === 'Playing' || $playbackState === 'Loading'
      ? 'local'
      : $mpdStatus?.state === 'Play'
        ? 'mpd'
        : $currentTrack
          ? 'local'
          : $mpdCurrentSong
            ? 'mpd'
            : null

  $: displayTitle =
    activeSource === 'mpd' ? ($mpdCurrentSong?.title ?? $mpdCurrentSong?.file ?? '') : ($currentTrack?.title ?? '')
  $: displayArtist = activeSource === 'mpd' ? ($mpdCurrentSong?.artist ?? null) : ($currentTrack?.artist_name ?? null)
  $: duration = activeSource === 'mpd' ? ($mpdStatus?.duration ?? 0) : ($currentTrack?.duration_seconds ?? 0)
  $: displayedPosition = seeking ? seekValue : activeSource === 'mpd' ? ($mpdStatus?.elapsed ?? 0) : $position
  $: isPlaying = activeSource === 'mpd' ? $mpdStatus?.state === 'Play' : $playbackState === 'Playing'
  $: isLoading = activeSource === 'local' && $playbackState === 'Loading'
  $: canGoPrevious = activeSource === 'mpd' ? true : activeSource === 'local' ? $hasPreviousTrack : false
  $: canGoNext = activeSource === 'mpd' ? true : activeSource === 'local' ? $hasNextTrack : false
  $: canPlayPause = activeSource !== null
  $: canStop = activeSource !== null

  function handlePlayPause() {
    if (activeSource === 'mpd') void mpdTogglePause()
    else void togglePause()
  }
  function handleNext() {
    if (activeSource === 'mpd') void mpdNext()
    else void playNext()
  }
  function handlePrevious() {
    if (activeSource === 'mpd') void mpdPrevious()
    else void playPrevious()
  }
  function handleStop() {
    if (activeSource === 'mpd') void mpdStop()
    else void stopTrack()
  }

  // Volumen unificado en 0..100 para mostrar (MPD ya usa esa escala; lo
  // local es un float 0..1) — se recuerda el último valor distinto de 0
  // para poder restaurarlo con un clic en el ícono de silenciar.
  $: displayVolumePercent = activeSource === 'mpd' ? ($mpdStatus?.volume ?? 0) : Math.round($volume * 100)
  let lastNonZeroVolumePercent = 100
  $: if (displayVolumePercent > 0) lastNonZeroVolumePercent = displayVolumePercent

  function handleVolumeInput(event: Event) {
    const value = Number((event.currentTarget as HTMLInputElement).value)
    if (activeSource === 'mpd') void mpdSetVolume(value)
    else void setVolume(value / 100)
  }

  function toggleMute() {
    const target = displayVolumePercent > 0 ? 0 : lastNonZeroVolumePercent || 100
    if (activeSource === 'mpd') void mpdSetVolume(target)
    else void setVolume(target / 100)
  }
</script>

<header>
  <div class="controls">
    <button on:click={handlePrevious} disabled={!canGoPrevious} title={$_('player.previous')}>
      <Icon name="previous" />
    </button>
    {#if isLoading}
      <span class="loading-dot" title={$_('player.loading')}></span>
    {:else}
      <button
        class="play-pause"
        on:click={handlePlayPause}
        disabled={!canPlayPause}
        title={isPlaying ? $_('player.pause') : $_('player.play')}
      >
        <Icon name={isPlaying ? 'pause' : 'play'} size={20} />
      </button>
    {/if}
    <button on:click={handleNext} disabled={!canGoNext} title={$_('player.next')}>
      <Icon name="next" />
    </button>
    <button on:click={handleStop} disabled={!canStop} title={$_('player.stop')}>
      <Icon name="stop" />
    </button>
  </div>

  <div class="now-playing">
    {#if activeSource === 'mpd' && $mpdCurrentSong}
      <MpdArt uri={$mpdCurrentSong.file} size={34} />
    {:else}
      <div class="art" class:empty={!cover}>
        {#if cover}
          <img src={cover} alt="" />
        {/if}
      </div>
    {/if}
    <div class="track-info">
      {#if activeSource}
        <div class="title-row">
          {#if activeSource === 'mpd'}<span class="source-badge">{$_('mpd.title')}</span>{/if}
          <strong title={displayTitle}>{displayTitle}</strong>
          {#if displayArtist}
            <span class="artist"> — {displayArtist}</span>
          {/if}
        </div>
        <div class="progress">
          <span class="time">{formatTime(displayedPosition)}</span>
          <input
            type="range"
            min="0"
            max={duration > 0 ? duration : Math.max(displayedPosition, 1)}
            step="1"
            disabled={duration <= 0}
            value={displayedPosition}
            on:input={handleSeekInput}
            on:change={handleSeekCommit}
          />
          <span class="time">{formatTime(duration)}</span>
        </div>
      {:else}
        <span class="idle-text">{$_('player.nothing_playing')}</span>
      {/if}
    </div>
  </div>

  <canvas bind:this={canvas} width="90" height="28"></canvas>

  <div class="volume">
    <button on:click={toggleMute} title={$_('player.volume')}>
      <Icon name={displayVolumePercent === 0 ? 'volume-mute' : 'volume'} size={16} />
    </button>
    <input type="range" min="0" max="100" step="1" value={displayVolumePercent} on:input={handleVolumeInput} />
  </div>
</header>

<style>
  header {
    display: flex;
    align-items: center;
    gap: 1rem;
    padding: 0.55rem 1rem;
    border-bottom: 1px solid var(--border);
    background: var(--sidebar-bg);
    min-height: 52px;
    box-sizing: border-box;
  }

  .controls {
    display: flex;
    align-items: center;
    gap: 0.25rem;
    flex-shrink: 0;
  }

  .controls button {
    display: flex;
    align-items: center;
    justify-content: center;
    background: none;
    border: none;
    color: var(--text-h);
    cursor: pointer;
    padding: 0.35rem;
    border-radius: 6px;
    opacity: 0.85;
  }

  .controls button:hover:not(:disabled) {
    background: var(--hover-bg);
    opacity: 1;
  }

  .controls button:disabled {
    opacity: 0.3;
    cursor: default;
  }

  .play-pause {
    color: var(--accent);
  }

  .loading-dot {
    width: 28px;
    height: 28px;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .loading-dot::after {
    content: '';
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent);
    animation: pulse 1s ease-in-out infinite;
  }
  @keyframes pulse {
    0%,
    100% {
      opacity: 0.3;
      transform: scale(0.85);
    }
    50% {
      opacity: 1;
      transform: scale(1);
    }
  }

  .now-playing {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    flex-grow: 1;
    min-width: 0;
  }

  .art {
    width: 34px;
    height: 34px;
    flex-shrink: 0;
    border-radius: 5px;
    overflow: hidden;
    background: var(--accent-bg);
  }
  .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .track-info {
    flex-grow: 1;
    min-width: 0;
  }

  .title-row {
    font-size: 0.85em;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    margin-bottom: 0.15rem;
  }
  .source-badge {
    display: inline-block;
    font-size: 0.65em;
    font-weight: 700;
    letter-spacing: 0.02em;
    padding: 0.1rem 0.4rem;
    margin-right: 0.4rem;
    border-radius: 4px;
    background: var(--accent-bg);
    color: var(--accent);
    vertical-align: middle;
  }
  .artist {
    opacity: 0.7;
  }

  .progress {
    display: flex;
    align-items: center;
    gap: 0.4rem;
  }
  .progress input[type='range'] {
    flex-grow: 1;
    accent-color: var(--accent);
    height: 4px;
  }
  .time {
    font-size: 0.72em;
    opacity: 0.65;
    min-width: 2.4em;
    text-align: center;
    flex-shrink: 0;
  }

  .idle-text {
    font-size: 0.85em;
    opacity: 0.6;
  }

  canvas {
    flex-shrink: 0;
    border-radius: 4px;
    background: var(--accent-bg);
  }

  .volume {
    display: flex;
    align-items: center;
    gap: 0.3rem;
    flex-shrink: 0;
  }
  .volume button {
    display: flex;
    align-items: center;
    justify-content: center;
    background: none;
    border: none;
    color: var(--text-h);
    cursor: pointer;
    padding: 0.25rem;
    border-radius: 6px;
    opacity: 0.85;
  }
  .volume button:hover {
    background: var(--hover-bg);
    opacity: 1;
  }
  .volume input[type='range'] {
    width: 70px;
    accent-color: var(--accent);
    height: 4px;
  }
</style>
