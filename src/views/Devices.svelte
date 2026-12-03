<script lang="ts">
  import { listen } from '@tauri-apps/api/event'
  import { onMount } from 'svelte'
  import { _ } from 'svelte-i18n'
  import {
    adoptExistingFiles,
    getCachedDeviceScan,
    identifyDetectedDevice,
    listAdbDevices,
    listMtpDevices,
    listSyncTargets,
    previewSyncPlan,
    registerSyncDevice,
    syncDevice,
    unregisterSyncDevice,
    updateDeviceTranscodeProfile,
  } from '../lib/api/sync'
  import { listUsbDevices } from '../lib/api/usb'
  import DeviceFolderBrowser from '../lib/components/DeviceFolderBrowser.svelte'
  import Icon from '../lib/components/Icon.svelte'
  import { deviceDashboards, patchDashboard } from '../lib/stores/deviceDashboard'
  import { backgroundTasks } from '../lib/stores/backgroundTasks'
  import { rescanLibraryInBackground } from '../lib/stores/library'
  import { adbDevices, devices, mtpDevices, usbDevices } from '../lib/stores/devices'
  import { errorKeyFrom } from '../lib/errorMap'
  import type { AdbDeviceSummary, Device, MtpDeviceSummary, ScanProgress, SyncProgress, SyncSummary } from '../lib/types'

  const LIST_LIMIT = 50

  let errorKey: string | null = null
  let refreshing = false

  /** "No se encontró el dispositivo" no se muestra — pasa seguido mientras
   * se prueba la conexión (USB desconectado un instante, todavía sin
   * autorizar, etc.) y no aporta nada agregar un cartel por cada intento. */
  function showError(err: unknown) {
    const key = errorKeyFrom(err)
    if (key === 'sync.errors.device_not_found') return
    errorKey = key
  }

  // Registro MTP (por índice de `listMtpDevices`) y ADB (por vendor/product
  // de `listAdbDevices`) usan formularios separados, pero solo uno puede
  // estar abierto a la vez — abrir uno cierra el otro para no confundir a
  // qué transporte corresponde `aliasInput`/`targetDirInput`, compartidos.
  let registeringIndex: number | null = null
  let registeringAdb: AdbDeviceSummary | null = null
  let browsingIndex: number | null = null
  let browsingAdb = false
  let aliasInput = ''
  let targetDirInput = 'Music'

  let syncingDeviceId: number | null = null
  let scanningDeviceId: number | null = null
  let browsingScanForDeviceId: number | null = null

  const DEFAULT_BITRATE: Record<string, number> = { mp3: 192, aac: 128, opus: 96 }

  let editingProfileDeviceId: number | null = null
  let profileEnabled = false
  let profileFormat: string | null = null
  let profileBitrate = 192

  type DeviceTab = 'general' | number
  let activeTab: DeviceTab = 'general'

  // Un dispositivo ya registrado no debería seguir ofreciéndose para
  // registrar de nuevo. El serial no sirve para reconocerlo: el mismo
  // teléfono reporta uno por MTP y otro distinto por ADB, y la lista MTP ni
  // siquiera lo lee (no abre sesión). Se compara primero por ids USB
  // (`Device.adb_vendor_id`/`adb_product_id`, iguales para los dos
  // transportes) y, si no alcanza, `identifyDetected` lee el marcador de
  // identidad del teléfono.
  function isKnownUsb(vendorId: number, productId: number, registered: Device[]): boolean {
    return registered.some((d) => d.adb_vendor_id === vendorId && d.adb_product_id === productId)
  }

  $: unregisteredMtpDevices = $mtpDevices.filter((mtp) => !isKnownUsb(mtp.vendor_id, mtp.product_id, $devices))
  $: unregisteredAdbDevices = $adbDevices.filter((adb) => !isKnownUsb(adb.vendor_id, adb.product_id, $devices))

  /** Pregunta al backend si alguno de los detectados que no se reconocieron
   * por ids USB es un dispositivo ya registrado (por su marcador). El
   * backend le anota los ids USB al registro encontrado, así que con
   * reemplazarlo en el store el filtro de arriba ya lo descarta. */
  async function identifyDetected() {
    if ($devices.length === 0) return
    const lookups = [
      ...unregisteredAdbDevices.map(
        (d) => () => identifyDetectedDevice('adb', { vendorId: d.vendor_id, productId: d.product_id }),
      ),
      ...unregisteredMtpDevices.map(
        (d) => () =>
          identifyDetectedDevice('mtp', { index: d.index, vendorId: d.vendor_id, productId: d.product_id }),
      ),
    ]
    // En serie: todas pasan por la misma sesión de dispositivo del backend.
    for (const lookup of lookups) {
      try {
        const known = await lookup()
        if (known) devices.update((list) => list.map((d) => (d.id === known.id ? known : d)))
      } catch {
        // No poder leer el marcador no es un error para el usuario: el
        // dispositivo simplemente se sigue ofreciendo para registrar.
      }
    }
  }

  $: libraryScanning = $backgroundTasks.some((t) => t.id === 'library-import')

  async function rescanLibrary() {
    await rescanLibraryInBackground()
    for (const device of $devices) void loadDashboard(device)
  }

  // Si la pestaña activa era la de un dispositivo que ya no está
  // registrado, vuelve a "General" en vez de quedarse en una pestaña
  // fantasma.
  $: if (typeof activeTab === 'number' && !$devices.some((d) => d.id === activeTab)) {
    activeTab = 'general'
  }

  $: activeDevice = typeof activeTab === 'number' ? $devices.find((d) => d.id === activeTab) : undefined

  async function loadDashboard(device: Device) {
    try {
      const [plan, orphans] = await Promise.all([previewSyncPlan(device.id), getCachedDeviceScan(device.id)])
      patchDashboard(device.id, { plan, orphans: orphans ?? [] })
    } catch (err) {
      showError(err)
    }
  }

  /** Cada listado es independiente — si uno falla (ej. detección ADB sin
   * permisos), no debe dejar a los demás sin actualizar ni fallar en
   * silencio (antes, un solo `await` que tirara error cortaba toda la
   * cadena sin mostrar nada, y "no se detectó ningún dispositivo" se veía
   * igual que un error real). */
  async function refresh() {
    refreshing = true
    errorKey = null
    const results = await Promise.allSettled([
      listUsbDevices().then((v) => usbDevices.set(v)),
      listMtpDevices().then((v) => mtpDevices.set(v)),
      listAdbDevices().then((v) => adbDevices.set(v)),
      listSyncTargets().then((registered) => {
        devices.set(registered)
        for (const device of registered) {
          void loadDashboard(device)
        }
      }),
    ])
    const failed = results.find((r) => r.status === 'rejected')
    if (failed && failed.status === 'rejected') {
      showError(failed.reason)
    }
    await identifyDetected()
    refreshing = false
  }

  function toHex(n: number): string {
    return n.toString(16).padStart(4, '0')
  }

  function startRegisterMtp(device: MtpDeviceSummary) {
    registeringIndex = device.index
    registeringAdb = null
    browsingAdb = false
    aliasInput = device.friendly_name
    targetDirInput = 'Music'
  }

  function startRegisterAdb(device: AdbDeviceSummary) {
    registeringAdb = device
    registeringIndex = null
    browsingIndex = null
    aliasInput = device.description
    targetDirInput = 'Music'
  }

  function cancelRegister() {
    registeringIndex = null
    registeringAdb = null
    browsingIndex = null
    browsingAdb = false
  }

  function toggleBrowser(index: number) {
    browsingIndex = browsingIndex === index ? null : index
  }

  function toggleAdbBrowser() {
    browsingAdb = !browsingAdb
  }

  function handleFolderSelected(path: string) {
    targetDirInput = path
    browsingIndex = null
    browsingAdb = false
  }

  async function confirmRegister() {
    if (!aliasInput.trim() || !targetDirInput.trim()) return
    errorKey = null
    let registered: Device
    try {
      if (registeringIndex !== null) {
        const mtp = $mtpDevices.find((d) => d.index === registeringIndex)
        registered = await registerSyncDevice(
          'mtp',
          { index: registeringIndex, vendorId: mtp?.vendor_id, productId: mtp?.product_id },
          aliasInput.trim(),
          targetDirInput.trim(),
        )
      } else if (registeringAdb) {
        registered = await registerSyncDevice(
          'adb',
          { vendorId: registeringAdb.vendor_id, productId: registeringAdb.product_id },
          aliasInput.trim(),
          targetDirInput.trim(),
        )
      } else {
        return
      }
      cancelRegister()
      await refresh()
      // Si el teléfono ya estaba registrado, el backend devuelve ese mismo
      // registro en vez de duplicarlo: se lleva al usuario a su pestaña.
      activeTab = registered.id
    } catch (err) {
      showError(err)
    }
  }

  function toggleMissing(deviceId: number) {
    const current = $deviceDashboards[deviceId]
    patchDashboard(deviceId, { showMissing: !(current?.showMissing ?? false) })
  }

  function toggleOrphans(deviceId: number) {
    const current = $deviceDashboards[deviceId]
    patchDashboard(deviceId, { showOrphans: !(current?.showOrphans ?? false) })
  }

  async function requestSync(deviceId: number) {
    errorKey = null
    syncingDeviceId = deviceId
    try {
      await syncDevice(deviceId)
      const plan = await previewSyncPlan(deviceId)
      patchDashboard(deviceId, { plan, syncProgress: null })
    } catch (err) {
      showError(err)
    } finally {
      syncingDeviceId = null
    }
  }

  function startScan(deviceId: number) {
    browsingScanForDeviceId = deviceId
  }

  function startEditProfile(device: Device) {
    editingProfileDeviceId = editingProfileDeviceId === device.id ? null : device.id
    profileEnabled = device.transcode_enabled
    profileFormat = device.target_format
    profileBitrate = device.target_bitrate ?? DEFAULT_BITRATE[device.target_format ?? 'mp3'] ?? 192
  }

  function handleFormatChange(format: string | null) {
    profileFormat = format
    if (format) profileBitrate = DEFAULT_BITRATE[format] ?? profileBitrate
  }

  async function handleUnregister(device: Device) {
    if (!confirm($_('devices.confirm_unregister', { values: { alias: device.alias } }))) return
    errorKey = null
    try {
      await unregisterSyncDevice(device.id)
      devices.update((list) => list.filter((d) => d.id !== device.id))
    } catch (err) {
      showError(err)
    }
  }

  async function saveProfile(deviceId: number) {
    errorKey = null
    try {
      const format = profileEnabled ? profileFormat : null
      const bitrate = profileEnabled && format ? profileBitrate : null
      const updated = await updateDeviceTranscodeProfile(deviceId, profileEnabled, format, bitrate)
      devices.update((list) => list.map((d) => (d.id === deviceId ? updated : d)))
      editingProfileDeviceId = null
    } catch (err) {
      showError(err)
    }
  }

  async function handleScan(deviceId: number, path: string) {
    browsingScanForDeviceId = null
    scanningDeviceId = deviceId
    errorKey = null
    try {
      const summary = await adoptExistingFiles(deviceId, path.split('/').filter((s) => s !== ''))
      const plan = await previewSyncPlan(deviceId)
      patchDashboard(deviceId, { orphans: summary.orphans, plan, scanProgress: null })
    } catch (err) {
      showError(err)
    } finally {
      scanningDeviceId = null
    }
  }

  onMount(() => {
    void refresh()

    const unlistenSync = listen<SyncProgress>('vitrola://sync-progress', (event) => {
      if (syncingDeviceId !== null) {
        patchDashboard(syncingDeviceId, { syncProgress: event.payload })
      }
    })
    const unlistenSummary = listen<SyncSummary>('vitrola://sync-summary', () => {
      if (syncingDeviceId !== null) {
        patchDashboard(syncingDeviceId, { syncProgress: null })
      }
    })
    const unlistenScan = listen<ScanProgress>('vitrola://adopt-progress', (event) => {
      if (scanningDeviceId !== null) {
        patchDashboard(scanningDeviceId, { scanProgress: event.payload })
      }
    })

    return () => {
      unlistenSync.then((f) => f()).catch(() => {})
      unlistenSummary.then((f) => f()).catch(() => {})
      unlistenScan.then((f) => f()).catch(() => {})
    }
  })
</script>

<section>
  <h2>{$_('menu.devices')}</h2>

  {#if errorKey}
    <p class="error">{$_(errorKey)}</p>
  {/if}

  <div class="tabs">
    <button class:active={activeTab === 'general'} on:click={() => (activeTab = 'general')}>
      {$_('devices.tab_general')}
    </button>
    {#each $devices as device (device.id)}
      <button class:active={activeTab === device.id} on:click={() => (activeTab = device.id)}>
        {device.alias}
      </button>
    {/each}
    <button class="library-scan-button" on:click={rescanLibrary} disabled={libraryScanning}>
      {libraryScanning ? $_('library.scanning') : $_('library.rescan_button')}
    </button>
    <button class="refresh-button" on:click={refresh} disabled={refreshing} title={$_('devices.refresh_button')}>
      <Icon name="refresh" size={14} />
    </button>
  </div>

  {#if activeTab === 'general'}
    <h3>{$_('devices.usb_section')}</h3>
    {#if $usbDevices.length === 0}
      <p class="empty">{$_('devices.no_devices')}</p>
      <p class="hint">{$_('devices.connect_prompt')}</p>
    {:else}
      <ul>
        {#each $usbDevices as dev (dev.bus_number + '-' + dev.address)}
          <li>{$_('devices.vendor')} 0x{toHex(dev.vendor_id)} / {$_('devices.product')} 0x{toHex(dev.product_id)}</li>
        {/each}
      </ul>
    {/if}

    <h3>{$_('devices.mtp_section')}</h3>
    {#if unregisteredMtpDevices.length === 0}
      <p class="empty">
        {$mtpDevices.length === 0 ? $_('devices.no_mtp_devices') : $_('devices.all_mtp_registered')}
      </p>
      {#if $mtpDevices.length === 0}
        <p class="hint">{$_('devices.mtp_hint')}</p>
      {/if}
    {:else}
      <ul class="registered">
        {#each unregisteredMtpDevices as device (device.index)}
          <li>
            <div class="row">
              <strong>{device.friendly_name}</strong>
              {#if registeringIndex !== device.index}
                <button on:click={() => startRegisterMtp(device)}>{$_('devices.register_button')}</button>
              {/if}
            </div>
            {#if registeringIndex === device.index}
              <div class="register-form">
                <label>
                  {$_('devices.alias_label')}
                  <input type="text" bind:value={aliasInput} placeholder={$_('devices.alias_placeholder')} />
                </label>
                <label>
                  {$_('devices.target_dir_label')}
                  <span class="target-dir-row">
                    <input
                      type="text"
                      bind:value={targetDirInput}
                      placeholder={$_('devices.target_dir_placeholder')}
                    />
                    <button type="button" on:click={() => toggleBrowser(device.index)}>
                      {$_('devices.browse_button')}
                    </button>
                  </span>
                </label>
                {#if browsingIndex === device.index}
                  <DeviceFolderBrowser
                    transport="mtp"
                    deviceIndex={device.index}
                    initialPath={targetDirInput}
                    onSelect={handleFolderSelected}
                    onClose={() => (browsingIndex = null)}
                  />
                {/if}
                <div class="register-actions">
                  <button on:click={confirmRegister}>{$_('devices.confirm_register')}</button>
                  <button on:click={cancelRegister}>{$_('devices.cancel_register')}</button>
                </div>
              </div>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}

    <h3>{$_('devices.adb_section')}</h3>
    {#if unregisteredAdbDevices.length === 0}
      <p class="empty">
        {$adbDevices.length === 0 ? $_('devices.no_adb_devices') : $_('devices.all_adb_registered')}
      </p>
      {#if $adbDevices.length === 0}
        <p class="hint">{$_('devices.adb_hint')}</p>
      {/if}
    {:else}
      <ul class="registered">
        {#each unregisteredAdbDevices as device (device.vendor_id + '-' + device.product_id)}
          {@const isRegistering = registeringAdb?.vendor_id === device.vendor_id && registeringAdb?.product_id === device.product_id}
          <li>
            <div class="row">
              <strong>{device.description}</strong>
              {#if !isRegistering}
                <button on:click={() => startRegisterAdb(device)}>{$_('devices.register_button')}</button>
              {/if}
            </div>
            {#if isRegistering}
              <div class="register-form">
                <label>
                  {$_('devices.alias_label')}
                  <input type="text" bind:value={aliasInput} placeholder={$_('devices.alias_placeholder')} />
                </label>
                <label>
                  {$_('devices.target_dir_label')}
                  <span class="target-dir-row">
                    <input
                      type="text"
                      bind:value={targetDirInput}
                      placeholder={$_('devices.target_dir_placeholder')}
                    />
                    <button type="button" on:click={toggleAdbBrowser}>{$_('devices.browse_button')}</button>
                  </span>
                </label>
                {#if browsingAdb}
                  <DeviceFolderBrowser
                    transport="adb"
                    vendorId={device.vendor_id}
                    productId={device.product_id}
                    initialPath={targetDirInput}
                    onSelect={handleFolderSelected}
                    onClose={() => (browsingAdb = false)}
                  />
                {/if}
                <div class="register-actions">
                  <button on:click={confirmRegister}>{$_('devices.confirm_register')}</button>
                  <button on:click={cancelRegister}>{$_('devices.cancel_register')}</button>
                </div>
              </div>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  {:else if activeDevice}
    {@const device = activeDevice}
    {@const dash = $deviceDashboards[device.id]}
    {@const pending = dash?.plan?.filter((entry) => entry.action === 'NeedsSync') ?? []}
    {@const orphans = dash?.orphans ?? []}
    <div class="device-card">
      <div class="card-header">
        <strong>{device.alias}</strong>
        <span class="badge">{device.sync_mode}</span>
        <span class="badge profile-badge">
          {device.transcode_enabled && device.target_format
            ? $_('devices.profile_summary', {
                values: { format: device.target_format.toUpperCase(), bitrate: device.target_bitrate },
              })
            : $_('devices.profile_summary_none')}
        </span>
        <div class="card-actions">
          <button on:click={() => startEditProfile(device)}>
            {$_('devices.transcode_profile_button')}
          </button>
          <button on:click={() => startScan(device.id)} disabled={scanningDeviceId === device.id}>
            {$_('devices.scan_button')}
          </button>
          <button
            on:click={() => requestSync(device.id)}
            disabled={syncingDeviceId === device.id || pending.length === 0}
          >
            {syncingDeviceId === device.id ? $_('devices.syncing_button') : $_('devices.sync_button')}
          </button>
          <button class="delete" on:click={() => handleUnregister(device)} title={$_('devices.unregister_button')}>
            <Icon name="trash" size={14} />
          </button>
        </div>
      </div>

      {#if editingProfileDeviceId === device.id}
        <div class="register-form">
          <label class="switch-row">
            <input type="checkbox" class="switch" bind:checked={profileEnabled} />
            {$_('devices.transcode_enabled_label')}
          </label>
          {#if profileEnabled}
            <label>
              {$_('devices.format_label')}
              <select value={profileFormat} on:change={(e) => handleFormatChange(e.currentTarget.value || null)}>
                <option value="">{$_('devices.format_none')}</option>
                <option value="mp3">{$_('devices.format_mp3')}</option>
                <option value="aac">{$_('devices.format_aac')}</option>
                <option value="opus">{$_('devices.format_opus')}</option>
              </select>
            </label>
            {#if profileFormat}
              <label>
                {$_('devices.bitrate_label')}
                <input type="number" min="32" max="512" step="8" bind:value={profileBitrate} />
              </label>
            {/if}
          {/if}
          <div class="register-actions">
            <button on:click={() => saveProfile(device.id)}>{$_('devices.save_profile_button')}</button>
            <button on:click={() => (editingProfileDeviceId = null)}>{$_('devices.cancel_register')}</button>
          </div>
        </div>
      {/if}

      {#if browsingScanForDeviceId === device.id}
        <p class="hint">{$_('devices.adopt_hint')}</p>
        <DeviceFolderBrowser
          deviceId={device.id}
          initialPath=""
          onSelect={(path) => handleScan(device.id, path)}
          onClose={() => (browsingScanForDeviceId = null)}
        />
      {/if}

      {#if scanningDeviceId === device.id}
        <progress class="bar"></progress>
        {#if dash?.scanProgress}
          <p class="hint">
            {$_('devices.scan_progress', {
              values: { files: dash.scanProgress.files_found, folders: dash.scanProgress.folders_scanned },
            })}
          </p>
        {/if}
      {/if}

      {#if syncingDeviceId === device.id && dash?.syncProgress}
        <progress class="bar" value={dash.syncProgress.synced} max={Math.max(dash.syncProgress.total, 1)}></progress>
        <p class="hint">
          {$_('devices.sync_progress', {
            values: {
              synced: dash.syncProgress.synced,
              total: dash.syncProgress.total,
              file: dash.syncProgress.current_file,
            },
          })}
        </p>
      {/if}

      {#if !dash || dash.plan === null}
        <p class="empty">{$_('devices.dashboard_loading')}</p>
      {:else if pending.length === 0 && orphans.length === 0}
        <p class="headline ok">{$_('devices.all_synced')}</p>
      {:else}
        {#if orphans.length > 0}
          <button class="headline" on:click={() => toggleOrphans(device.id)}>
            <span class="chevron" class:expanded={dash.showOrphans}>
              <Icon name="chevron-down" size={14} />
            </span>
            {$_('devices.orphans_headline', { values: { count: orphans.length } })}
          </button>
          {#if dash.showOrphans}
            <ul class="file-list">
              {#each orphans.slice(0, LIST_LIMIT) as file (file.path)}
                <li>{file.name} <span class="path">{file.path}</span></li>
              {/each}
            </ul>
            {#if orphans.length > LIST_LIMIT}
              <p class="hint">
                {$_('devices.list_truncated', { values: { shown: LIST_LIMIT, total: orphans.length } })}
              </p>
            {/if}
          {/if}
        {/if}
        {#if pending.length > 0}
          <button class="headline" on:click={() => toggleMissing(device.id)}>
            <span class="chevron" class:expanded={dash.showMissing}>
              <Icon name="chevron-down" size={14} />
            </span>
            {$_('devices.missing_headline', { values: { count: pending.length, total: dash.plan.length } })}
          </button>
          {#if dash.showMissing}
            <ul class="file-list">
              {#each pending.slice(0, LIST_LIMIT) as entry (entry.track_id)}
                <li>{entry.title}{#if entry.artist_name} — {entry.artist_name}{/if}</li>
              {/each}
            </ul>
            {#if pending.length > LIST_LIMIT}
              <p class="hint">
                {$_('devices.list_truncated', { values: { shown: LIST_LIMIT, total: pending.length } })}
              </p>
            {/if}
          {/if}
        {/if}
      {/if}
    </div>
  {/if}
</section>

<style>
  section {
    padding: 1.5rem;
    width: 100%;
  }
  h3 {
    margin-top: 1.5rem;
  }
  .tabs {
    display: flex;
    gap: 0.4rem;
    margin-bottom: 1rem;
    border-bottom: 1px solid var(--border);
  }
  .tabs button {
    background: none;
    border: none;
    padding: 0.5rem 0.9rem;
    color: var(--text);
    opacity: 0.7;
    cursor: pointer;
    border-bottom: 2px solid transparent;
  }
  .tabs button:hover {
    opacity: 1;
  }
  .tabs button.active {
    opacity: 1;
    color: var(--accent);
    border-bottom-color: var(--accent);
    font-weight: 600;
  }
  .library-scan-button {
    margin-left: auto;
    align-self: center;
    font-size: 0.85em;
  }
  .refresh-button {
    margin-left: 0.25rem;
    align-self: center;
    border-radius: 999px;
  }
  .refresh-button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .empty {
    opacity: 0.7;
  }
  .hint {
    opacity: 0.5;
    font-size: 0.9em;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 0.6rem;
  }
  .badge {
    font-size: 0.75em;
    padding: 0.1rem 0.5rem;
    border-radius: 999px;
    background: var(--accent-bg);
    color: var(--accent);
  }
  .register-form {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 0.8rem;
    margin: 0.5rem 0 0.8rem;
    padding: 0.6rem 0.8rem;
    border: 1px solid var(--border);
    border-radius: 8px;
  }
  .register-form label {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    font-size: 0.85em;
  }
  .switch-row {
    flex-direction: row !important;
    align-items: center;
    gap: 0.55rem !important;
    cursor: pointer;
  }
  .switch {
    appearance: none;
    -webkit-appearance: none;
    position: relative;
    flex-shrink: 0;
    width: 2.3rem;
    height: 1.3rem;
    margin: 0;
    border-radius: 999px;
    background: var(--border);
    cursor: pointer;
    transition: background 0.15s ease;
  }
  .switch::before {
    content: '';
    position: absolute;
    top: 2px;
    left: 2px;
    width: calc(1.3rem - 4px);
    height: calc(1.3rem - 4px);
    border-radius: 50%;
    background: var(--card-bg);
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.25);
    transition: transform 0.15s ease;
  }
  .switch:checked {
    background: var(--accent);
  }
  .switch:checked::before {
    transform: translateX(1rem);
  }
  .switch:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .target-dir-row {
    display: flex;
    gap: 0.4rem;
  }
  .register-actions {
    display: flex;
    gap: 0.5rem;
  }
  .error {
    color: #e5484d;
  }

  .device-card {
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 0.9rem 1rem;
    background: var(--sidebar-bg);
  }
  .card-header {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.6rem;
    margin-bottom: 0.6rem;
  }
  .card-actions {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    margin-left: auto;
  }
  .delete {
    background: none;
    border: none;
    color: var(--text);
    opacity: 0.6;
    cursor: pointer;
    padding: 0.4rem;
    flex-shrink: 0;
  }
  .delete:hover {
    opacity: 1;
    color: #e5484d;
  }
  .bar {
    width: 100%;
    height: 6px;
    margin: 0.4rem 0 0.2rem;
    accent-color: var(--accent);
    border-radius: 999px;
    overflow: hidden;
  }
  .headline {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    width: 100%;
    text-align: left;
    background: none;
    border: none;
    padding: 0.4rem 0;
    color: var(--text-h);
    font-size: 0.92em;
    cursor: pointer;
  }
  .headline:hover {
    color: var(--accent);
  }
  .headline.ok {
    color: var(--accent);
    cursor: default;
  }
  .chevron {
    display: inline-flex;
    flex-shrink: 0;
    opacity: 0.7;
    transition: transform 0.15s ease;
  }
  .chevron.expanded {
    transform: rotate(180deg);
  }
  ul.file-list {
    list-style: none;
    margin: 0 0 0.4rem;
    padding: 0 0 0 1.6rem;
    font-size: 0.88em;
    opacity: 0.9;
    max-height: 220px;
    overflow-y: auto;
  }
  ul.file-list .path {
    opacity: 0.6;
    font-size: 0.9em;
  }
</style>
