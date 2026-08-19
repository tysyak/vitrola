<script lang="ts">
  import { onMount } from 'svelte'
  import { _ } from 'svelte-i18n'
  import {
    createAdbFolder,
    createDeviceFolder,
    createMtpFolder,
    listAdbFolders,
    listDeviceFolders,
    listMtpFolders,
  } from '../api/sync'
  import { errorKeyFrom } from '../errorMap'

  /** Explorador transporte-agnóstico: mismo componente para MTP, ADB, y
   * para un dispositivo ya registrado (`deviceId`, que usa el transporte
   * disponible en ese momento sin importar con cuál se registró). Pasar
   * `deviceId` tiene prioridad sobre `transport`. */
  export let transport: 'mtp' | 'adb' = 'mtp'
  export let deviceIndex = 0
  export let vendorId = 0
  export let productId = 0
  export let deviceId: number | undefined = undefined
  /** Ruta inicial (ej. el valor ya tipeado en el input), separada por `/`. */
  export let initialPath = ''
  export let onSelect: (path: string) => void
  export let onClose: () => void

  let pathSegments: string[] = initialPath.split('/').filter((s) => s.trim() !== '')
  let folders: string[] = []
  let loading = true
  let errorKey: string | null = null
  let newFolderName = ''
  let creating = false

  function listFolders(path: string[]) {
    if (deviceId !== undefined) return listDeviceFolders(deviceId, path)
    return transport === 'adb' ? listAdbFolders(vendorId, productId, path) : listMtpFolders(deviceIndex, path)
  }

  function createFolder(path: string[], name: string) {
    if (deviceId !== undefined) return createDeviceFolder(deviceId, path, name)
    return transport === 'adb'
      ? createAdbFolder(vendorId, productId, path, name)
      : createMtpFolder(deviceIndex, path, name)
  }

  async function loadFolders() {
    loading = true
    errorKey = null
    try {
      folders = await listFolders(pathSegments)
    } catch (err) {
      errorKey = errorKeyFrom(err)
      folders = []
    } finally {
      loading = false
    }
  }

  function enterFolder(name: string) {
    pathSegments = [...pathSegments, name]
    void loadFolders()
  }

  function goToLevel(index: number) {
    pathSegments = pathSegments.slice(0, index)
    void loadFolders()
  }

  async function createAndEnter() {
    const name = newFolderName.trim()
    if (!name) return
    creating = true
    errorKey = null
    try {
      await createFolder(pathSegments, name)
      newFolderName = ''
      enterFolder(name)
    } catch (err) {
      errorKey = errorKeyFrom(err)
    } finally {
      creating = false
    }
  }

  function selectCurrent() {
    onSelect(pathSegments.join('/'))
  }

  onMount(loadFolders)
</script>

<div class="browser">
  <div class="breadcrumb">
    <button on:click={() => goToLevel(0)}>/</button>
    {#each pathSegments as segment, i (i)}
      <span>/</span>
      <button on:click={() => goToLevel(i + 1)}>{segment}</button>
    {/each}
  </div>

  {#if errorKey}
    <p class="error">{$_(errorKey)}</p>
  {/if}

  {#if loading}
    <p class="empty">{$_('devices.browser_loading')}</p>
  {:else if folders.length === 0}
    <p class="empty">{$_('devices.browser_empty')}</p>
  {:else}
    <ul>
      {#each folders as folder (folder)}
        <li>
          <button class="folder-button" on:click={() => enterFolder(folder)}>📁 {folder}</button>
        </li>
      {/each}
    </ul>
  {/if}

  <div class="new-folder">
    <input
      type="text"
      bind:value={newFolderName}
      placeholder={$_('devices.new_folder_placeholder')}
      on:keydown={(e) => e.key === 'Enter' && createAndEnter()}
    />
    <button on:click={createAndEnter} disabled={creating || !newFolderName.trim()}>
      {$_('devices.new_folder_button')}
    </button>
  </div>

  <div class="browser-actions">
    <button on:click={selectCurrent}>{$_('devices.use_this_folder')}</button>
    <button on:click={onClose}>{$_('devices.cancel_register')}</button>
  </div>
</div>

<style>
  .browser {
    margin: 0.5rem 0 0.8rem;
    padding: 0.6rem 0.8rem;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--sidebar-bg);
  }
  .breadcrumb {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.2rem;
    margin-bottom: 0.5rem;
    font-size: 0.9em;
  }
  .breadcrumb button {
    background: none;
    border: none;
    color: var(--accent);
    cursor: pointer;
    padding: 0.1rem 0.2rem;
  }
  .breadcrumb span {
    opacity: 0.5;
  }
  ul {
    list-style: none;
    margin: 0 0 0.6rem;
    padding: 0;
    max-height: 220px;
    overflow-y: auto;
  }
  .folder-button {
    display: block;
    width: 100%;
    text-align: left;
    background: none;
    border: none;
    padding: 0.35rem 0.4rem;
    color: var(--text);
    cursor: pointer;
    border-radius: 5px;
  }
  .folder-button:hover {
    background: var(--hover-bg);
  }
  .new-folder {
    display: flex;
    gap: 0.5rem;
    margin-bottom: 0.6rem;
  }
  .new-folder input {
    flex-grow: 1;
  }
  .browser-actions {
    display: flex;
    gap: 0.5rem;
  }
  .empty {
    opacity: 0.7;
    font-size: 0.9em;
  }
  .error {
    color: #e5484d;
    font-size: 0.9em;
  }
</style>
