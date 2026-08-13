<script lang="ts">
  import { convertFileSrc } from '@tauri-apps/api/core'

  /**
   * Overlay simple con un `<video>` nativo del WebView: `cpal` es audio-only
   * (module 5), así que un video descargado no pasa por el motor de audio
   * ni por la cola de reproducción en absoluto — es un pipeline aparte,
   * deliberadamente desacoplado del resto del reproductor.
   */
  export let filePath: string
  export let title: string
  export let onClose: () => void
</script>

<div
  class="backdrop"
  on:click={onClose}
  on:keydown={(e) => e.key === 'Escape' && onClose()}
  role="button"
  tabindex="-1"
>
  <!-- svelte-ignore a11y-click-events-have-key-events -->
  <div class="player" on:click|stopPropagation role="dialog" aria-modal="true" aria-label={title} tabindex="-1">
    <header>
      <strong title={title}>{title}</strong>
      <button class="close" on:click={onClose}>×</button>
    </header>
    <!-- svelte-ignore a11y-media-has-caption -->
    <video src={convertFileSrc(filePath)} controls autoplay></video>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.65);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 100;
  }
  .player {
    background: var(--sidebar-bg);
    border-radius: 10px;
    padding: 0.8rem;
    max-width: min(90vw, 1100px);
    width: 100%;
    box-shadow: 0 8px 30px rgba(0, 0, 0, 0.4);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 0.6rem;
    gap: 1rem;
  }
  header strong {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .close {
    background: none;
    border: none;
    color: var(--text);
    font-size: 1.4em;
    line-height: 1;
    cursor: pointer;
    padding: 0.1rem 0.4rem;
    flex-shrink: 0;
  }
  .close:hover {
    color: #e5484d;
  }
  video {
    width: 100%;
    max-height: 75vh;
    border-radius: 6px;
    display: block;
    background: #000;
  }
</style>
