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
    spectrum,
    stopTrack,
    togglePause,
  } from '../stores/player'
  import { hasNextTrack, hasPreviousTrack, queue } from '../stores/queue'
  import { currentView } from '../stores/view'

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

    const gap = 2
    const barWidth = (width - gap * (bars.length - 1)) / bars.length
    const accent =
      getComputedStyle(document.documentElement).getPropertyValue('--accent').trim() || '#aa3bff'

    bars.forEach((value, i) => {
      const barHeight = Math.max(2, value * height)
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
</script>

<footer class:idle={!$currentTrack}>
  <div class="info">
    {#if $currentTrack}
      <strong title={$currentTrack.title}>{$currentTrack.title}</strong>
    {:else}
      <span class="idle-text">{$_('player.nothing_playing')}</span>
    {/if}
  </div>

  <canvas bind:this={canvas} width="160" height="40"></canvas>

  {#if $currentTrack}
    <div class="progress">
      <span class="time">{formatTime(displayedPosition)}</span>
      <input
        type="range"
        min="0"
        max={duration > 0 ? duration : 1}
        step="1"
        disabled={duration <= 0}
        value={displayedPosition}
        on:input={handleSeekInput}
        on:change={handleSeekCommit}
      />
      <span class="time">{formatTime(duration)}</span>
    </div>

    <div class="controls">
      <button on:click={playPrevious} disabled={!$hasPreviousTrack} title={$_('player.previous')}>
        ⏮
      </button>
      {#if $playbackState === 'Loading'}
        <span class="loading-text">{$_('player.loading')}</span>
      {:else}
        <button
          on:click={togglePause}
          title={$playbackState === 'Playing' ? $_('player.pause') : $_('player.play')}
        >
          {$playbackState === 'Playing' ? '⏸' : '▶'}
        </button>
      {/if}
      <button on:click={playNext} disabled={!$hasNextTrack} title={$_('player.next')}>⏭</button>
      <button on:click={stopTrack} title={$_('player.stop')}>⏹</button>
      <button
        class="queue-toggle"
        class:active={$currentView === 'queue'}
        on:click={() => currentView.set('queue')}
        title={$_('player.queue')}
      >
        {$_('player.queue')} ({$queue.length})
      </button>
    </div>
  {/if}
</footer>

<style>
  footer {
    display: flex;
    align-items: center;
    gap: 1rem;
    padding: 0.6rem 1rem;
    border-top: 1px solid var(--border);
    background: var(--bg);
    min-height: 56px;
    box-sizing: border-box;
  }
  footer.idle {
    opacity: 0.6;
  }
  .info {
    min-width: 120px;
    max-width: 200px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.9em;
    flex-shrink: 0;
  }
  canvas {
    flex-shrink: 0;
    border-radius: 4px;
    background: var(--accent-bg);
  }
  .progress {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-grow: 1;
    min-width: 0;
  }
  .progress input[type='range'] {
    flex-grow: 1;
    accent-color: var(--accent);
  }
  .time {
    font-size: 0.78em;
    opacity: 0.7;
    min-width: 2.5em;
    text-align: center;
  }
  .controls {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    flex-shrink: 0;
  }
  .queue-toggle {
    font-size: 0.8em;
  }
  .queue-toggle.active {
    background: var(--accent-bg);
    color: var(--accent);
  }
  .idle-text {
    opacity: 0.7;
    font-size: 0.9em;
  }
  .loading-text {
    font-size: 0.85em;
    opacity: 0.75;
    padding: 0.3rem 0.5rem;
  }
</style>
