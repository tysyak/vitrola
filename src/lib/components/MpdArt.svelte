<script lang="ts">
  import { convertFileSrc } from '@tauri-apps/api/core'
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

  // Reactivo (no `onMount`): esta misma instancia se reutiliza para el
  // "sonando ahora" de MPD, donde `uri` cambia con cada canción sin que
  // el componente se desmonte — un `onMount` solo correría una vez y la
  // carátula quedaría pegada a la primera canción mostrada. La guarda
  // `uri === requested` evita que una resolución vieja (si el usuario
  // salta de canción rápido) pise el resultado de una más nueva.
  $: {
    loaded = false
    path = null
    const requested = uri
    resolveMpdArt(requested).then((resolved) => {
      if (uri === requested) {
        path = resolved
        loaded = true
      }
    })
  }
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
