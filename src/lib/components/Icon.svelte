<script lang="ts" context="module">
  export type IconName =
    | 'songs'
    | 'albums'
    | 'artists'
    | 'queue'
    | 'devices'
    | 'settings'
    | 'previous'
    | 'play'
    | 'pause'
    | 'next'
    | 'stop'
    | 'volume'
    | 'volume-mute'
    | 'youtube'
    | 'playlists'
    | 'trash'
    | 'refresh'
    | 'tag'
    | 'search'
    | 'close'
    | 'arrow-up'
    | 'mpd-remote'
    | 'shuffle'
    | 'repeat'
    | 'chevron-down'
</script>

<script lang="ts">
  export let name: IconName
  export let size = 18
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="1.8"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  {#if name === 'songs'}
    <circle cx="6" cy="18" r="3" />
    <circle cx="18" cy="16" r="3" />
    <path d="M9 18V4l10-2v14" />
  {:else if name === 'albums'}
    <circle cx="12" cy="12" r="9" />
    <circle cx="12" cy="12" r="2.5" fill="currentColor" />
  {:else if name === 'artists'}
    <circle cx="12" cy="8" r="4" />
    <path d="M4 20c0-4 3.5-6 8-6s8 2 8 6" />
  {:else if name === 'queue'}
    <line x1="4" y1="6" x2="20" y2="6" />
    <line x1="4" y1="12" x2="20" y2="12" />
    <line x1="4" y1="18" x2="14" y2="18" />
  {:else if name === 'devices'}
    <rect x="7" y="2" width="10" height="20" rx="2" />
    <line x1="11" y1="18" x2="13" y2="18" />
  {:else if name === 'settings'}
    <circle cx="12" cy="12" r="3" />
    <line x1="12" y1="2" x2="12" y2="5" />
    <line x1="12" y1="19" x2="12" y2="22" />
    <line x1="2" y1="12" x2="5" y2="12" />
    <line x1="19" y1="12" x2="22" y2="12" />
    <line x1="4.5" y1="4.5" x2="6.6" y2="6.6" />
    <line x1="17.4" y1="17.4" x2="19.5" y2="19.5" />
    <line x1="4.5" y1="19.5" x2="6.6" y2="17.4" />
    <line x1="17.4" y1="6.6" x2="19.5" y2="4.5" />
  {:else if name === 'previous'}
    <line x1="5" y1="4" x2="5" y2="20" />
    <path d="M19 4 9 12l10 8Z" fill="currentColor" stroke="none" />
  {:else if name === 'play'}
    <path d="M6 3v18l15-9Z" fill="currentColor" stroke="none" />
  {:else if name === 'pause'}
    <rect x="5" y="4" width="5" height="16" fill="currentColor" stroke="none" />
    <rect x="14" y="4" width="5" height="16" fill="currentColor" stroke="none" />
  {:else if name === 'next'}
    <line x1="19" y1="4" x2="19" y2="20" />
    <path d="M5 4l10 8-10 8Z" fill="currentColor" stroke="none" />
  {:else if name === 'stop'}
    <rect x="6" y="6" width="12" height="12" rx="1.5" fill="currentColor" stroke="none" />
  {:else if name === 'volume'}
    <path d="M4 9v6h4l5 4V5L8 9H4Z" fill="currentColor" stroke="none" />
    <path d="M16.5 9a4.5 4.5 0 0 1 0 6" />
    <path d="M19 6.5a8 8 0 0 1 0 11" />
  {:else if name === 'volume-mute'}
    <path d="M4 9v6h4l5 4V5L8 9H4Z" fill="currentColor" stroke="none" />
    <line x1="16" y1="9" x2="21" y2="15" />
    <line x1="21" y1="9" x2="16" y2="15" />
  {:else if name === 'youtube'}
    <rect x="2.5" y="5.5" width="19" height="13" rx="3.5" />
    <path d="M10.5 9.3v5.4l5-2.7Z" fill="currentColor" stroke="none" />
  {:else if name === 'playlists'}
    <line x1="4" y1="6" x2="15" y2="6" />
    <line x1="4" y1="12" x2="15" y2="12" />
    <line x1="4" y1="18" x2="11" y2="18" />
    <circle cx="19" cy="15.5" r="2.6" />
    <line x1="21.6" y1="15.5" x2="21.6" y2="8" />
    <path d="M21.6 8 18.5 9v2" />
  {:else if name === 'trash'}
    <path d="M4 7h16" />
    <path d="M9 7V4.5h6V7" />
    <path d="M6 7l1 13h10l1-13" />
    <line x1="10" y1="10.5" x2="10" y2="17" />
    <line x1="14" y1="10.5" x2="14" y2="17" />
  {:else if name === 'refresh'}
    <path d="M4 12a8 8 0 0 1 14-5.2M20 12a8 8 0 0 1-14 5.2" />
    <path d="M18 3v4h-4" />
    <path d="M6 21v-4h4" />
  {:else if name === 'tag'}
    <path d="M11.5 3.5 20 3.5 20 12 12.5 20.5 3.5 12Z" />
    <circle cx="8" cy="8" r="1.4" fill="currentColor" stroke="none" />
  {:else if name === 'search'}
    <circle cx="10.5" cy="10.5" r="6.5" />
    <line x1="15.5" y1="15.5" x2="21" y2="21" />
  {:else if name === 'close'}
    <line x1="5" y1="5" x2="19" y2="19" />
    <line x1="19" y1="5" x2="5" y2="19" />
  {:else if name === 'arrow-up'}
    <line x1="12" y1="19" x2="12" y2="6" />
    <path d="M6 12l6-6 6 6" />
  {:else if name === 'mpd-remote'}
    <rect x="3" y="14" width="6" height="5" rx="1.2" />
    <path d="M6 10.5a8 8 0 0 1 8 8" />
    <path d="M6 6.2a12.3 12.3 0 0 1 12.3 12.3" />
  {:else if name === 'shuffle'}
    <path d="M16 3h5v5" />
    <line x1="4" y1="20" x2="21" y2="3" />
    <path d="M21 16v5h-5" />
    <line x1="15" y1="15" x2="21" y2="21" />
    <line x1="4" y1="4" x2="9" y2="9" />
  {:else if name === 'repeat'}
    <path d="M17 1 21 5 17 9" />
    <path d="M3 11V9a4 4 0 0 1 4-4h14" />
    <path d="M7 23 3 19 7 15" />
    <path d="M21 13v2a4 4 0 0 1-4 4H3" />
  {:else if name === 'chevron-down'}
    <path d="M6 9l6 6 6-6" />
  {/if}
</svg>
