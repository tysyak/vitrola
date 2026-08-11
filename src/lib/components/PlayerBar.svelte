<script lang="ts">
  import { onMount } from 'svelte'
  import { _ } from 'svelte-i18n'
  import { currentTrack, playbackState, spectrum, stopTrack, togglePause } from '../stores/player'

  let canvas: HTMLCanvasElement
  let ctx: CanvasRenderingContext2D | null = null

  onMount(() => {
    // El <canvas> ahora se renderiza siempre (ver template), así que esto
    // no debería poder ser null; el guard es solo defensa en profundidad.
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
</script>

<footer class:idle={!$currentTrack}>
  <div class="info">
    {#if $currentTrack}
      <strong title={$currentTrack.title}>{$currentTrack.title}</strong>
    {:else}
      <span class="idle-text">{$_('player.nothing_playing')}</span>
    {/if}
  </div>

  <!-- Siempre montado (nunca dentro de un {#if}): si viviera solo dentro
       del bloque "hay pista sonando", en el primer render (sin pista
       todavía) el elemento no existiría y bind:this dejaría `canvas` en
       undefined, haciendo que onMount reviente al llamar getContext(). -->
  <canvas bind:this={canvas} width="240" height="40"></canvas>

  {#if $currentTrack}
    <div class="controls">
      {#if $playbackState === 'Loading'}
        <span class="loading-text">{$_('player.loading')}</span>
      {:else}
        <button on:click={togglePause}>
          {$playbackState === 'Playing' ? $_('player.pause') : $_('player.play')}
        </button>
      {/if}
      <button on:click={stopTrack}>{$_('player.stop')}</button>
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
  .loading-text {
    font-size: 0.85em;
    opacity: 0.75;
    padding: 0.3rem 0.5rem;
  }
</style>
