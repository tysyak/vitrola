<script lang="ts">
  export let name:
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
  {/if}
</svg>
