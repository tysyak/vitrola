<script lang="ts">
  import { convertFileSrc } from '@tauri-apps/api/core'
  import { onMount } from 'svelte'
  import { resolveMpdArt } from '../mpdArtCache'

  /** URI de MPD (relativo a su `music_directory`), no un path local. */
  export let uri: string
  export let size = 40
  /** Ocupa el 100% del contenedor (tarjetas de grilla) en vez de un tamaño fijo en px. */
  export let fill = false
  /** Avatar circular (grilla de Artistas) en vez de esquinas redondeadas. */
  export let circle = false

  let path: string | null = null
  let loaded = false

  onMount(async () => {
    path = await resolveMpdArt(uri)
    loaded = true
  })
</script>

<div
  class="mpd-art"
  class:fill
  class:circle
  class:empty={loaded && !path}
  style={fill ? undefined : `width: ${size}px; height: ${size}px`}
>
  {#if path}
    <img src={convertFileSrc(path)} alt="" />
  {/if}
</div>

<style>
  .mpd-art {
    flex-shrink: 0;
    border-radius: 5px;
    overflow: hidden;
    background: var(--accent-bg);
  }
  .mpd-art.fill {
    width: 100%;
    aspect-ratio: 1;
    margin-bottom: 0.3rem;
    border-radius: 8px;
  }
  .mpd-art.circle {
    border-radius: 50%;
  }
  .mpd-art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
</style>
