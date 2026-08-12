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
  import { hasNextTrack, hasPreviousTrack } from '../stores/queue'
  import { coverArtSrc } from '../coverArt'
  import Icon from './Icon.svelte'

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
    void seekTo(value)
  }

  $: duration = $currentTrack?.duration_seconds ?? 0
  $: displayedPosition = seeking ? seekValue : $position
  $: cover = coverArtSrc($currentTrack?.cover_art_path)

  // Recuerda el último volumen distinto de 0 para poder restaurarlo con un
  // solo clic en el ícono de silenciar, en vez de dejar al usuario tener
  // que arrastrar la barra de nuevo desde 0.
  let lastNonZeroVolume = 1
  $: if ($volume > 0) lastNonZeroVolume = $volume

  function handleVolumeInput(event: Event) {
    const value = Number((event.currentTarget as HTMLInputElement).value)
    void setVolume(value / 100)
  }

  function toggleMute() {
    void setVolume($volume > 0 ? 0 : lastNonZeroVolume || 1)
  }
</script>

<header>
  <div class="controls">
    <button on:click={playPrevious} disabled={!$hasPreviousTrack} title={$_('player.previous')}>
      <Icon name="previous" />
    </button>
    {#if $playbackState === 'Loading'}
      <span class="loading-dot" title={$_('player.loading')}></span>
    {:else}
      <button
        class="play-pause"
        on:click={togglePause}
        disabled={!$currentTrack}
        title={$playbackState === 'Playing' ? $_('player.pause') : $_('player.play')}
      >
        <Icon name={$playbackState === 'Playing' ? 'pause' : 'play'} size={20} />
      </button>
    {/if}
    <button on:click={playNext} disabled={!$hasNextTrack} title={$_('player.next')}>
      <Icon name="next" />
    </button>
    <button on:click={stopTrack} disabled={!$currentTrack} title={$_('player.stop')}>
      <Icon name="stop" />
    </button>
  </div>

  <div class="now-playing">
    <div class="art" class:empty={!cover}>
      {#if cover}
        <img src={cover} alt="" />
      {/if}
    </div>
    <div class="track-info">
      {#if $currentTrack}
        <div class="title-row">
          <strong title={$currentTrack.title}>{$currentTrack.title}</strong>
          {#if $currentTrack.artist_name}
            <span class="artist"> — {$currentTrack.artist_name}</span>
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
      <Icon name={$volume === 0 ? 'volume-mute' : 'volume'} size={16} />
    </button>
    <input
      type="range"
      min="0"
      max="100"
      step="1"
      value={Math.round($volume * 100)}
      on:input={handleVolumeInput}
    />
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
