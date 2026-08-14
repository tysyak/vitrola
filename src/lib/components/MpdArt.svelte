<script lang="ts">
  import { convertFileSrc } from '@tauri-apps/api/core'
  import { onMount } from 'svelte'
  import { getMpdArt } from '../api/mpd'

  /** URI de MPD (relativo a su `music_directory`), no un path local. */
  export let uri: string
  export let size = 40

  let path: string | null = null
  let loaded = false

  onMount(async () => {
    path = await getMpdArt(uri).catch(() => null)
    loaded = true
  })
</script>

<div class="mpd-art" class:empty={loaded && !path} style="width: {size}px; height: {size}px">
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
  .mpd-art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
</style>
