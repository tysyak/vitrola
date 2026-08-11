<script lang="ts">
  import { onMount } from 'svelte'
  import { _ } from 'svelte-i18n'
  import { currentTrack, playbackState, spectrum, stopTrack, togglePause } from '../stores/player'

  let canvas: HTMLCanvasElement
  let ctx: CanvasRenderingContext2D | null = null

  onMount(() => {
    ctx = canvas.getContext('2d')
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
</script>

<footer class:idle={!$currentTrack}>
  {#if $currentTrack}
    <div class="info">
      <strong title={$currentTrack.title}>{$currentTrack.title}</strong>
    </div>
    <canvas bind:this={canvas} width="240" height="40"></canvas>
    <div class="controls">
      <button on:click={togglePause}>
        {$playbackState === 'Playing' ? $_('player.pause') : $_('player.play')}
      </button>
      <button on:click={stopTrack}>{$_('player.stop')}</button>
    </div>
  {:else}
    <span class="idle-text">{$_('player.nothing_playing')}</span>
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
    min-width: 140px;
    max-width: 240px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.9em;
  }
  canvas {
    flex-shrink: 0;
    border-radius: 4px;
    background: var(--accent-bg);
  }
  .controls {
    display: flex;
    gap: 0.4rem;
    flex-shrink: 0;
  }
  .idle-text {
    opacity: 0.7;
    font-size: 0.9em;
  }
</style>
