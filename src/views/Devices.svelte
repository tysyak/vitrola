<script lang="ts">
  import { onMount } from 'svelte'
  import { _ } from 'svelte-i18n'
  import { listUsbDevices } from '../lib/api/usb'
  import { listSyncTargets, previewSyncPlan, syncDevice } from '../lib/api/sync'
  import { devices, usbDevices } from '../lib/stores/devices'
  import { errorKeyFrom } from '../lib/errorMap'
  import type { SyncPlanEntry } from '../lib/types'

  let errorKey: string | null = null
  let plansByDevice: Record<number, SyncPlanEntry[]> = {}

  async function refresh() {
    usbDevices.set(await listUsbDevices())
    devices.set(await listSyncTargets())
  }

  function toHex(n: number): string {
    return n.toString(16).padStart(4, '0')
  }

  async function showPlan(deviceId: number) {
    errorKey = null
    try {
      plansByDevice = { ...plansByDevice, [deviceId]: await previewSyncPlan(deviceId) }
    } catch (err) {
      errorKey = errorKeyFrom(err)
    }
  }

  async function requestSync(deviceId: number) {
    errorKey = null
    try {
      await syncDevice(deviceId)
    } catch (err) {
      errorKey = errorKeyFrom(err)
    }
  }

  onMount(refresh)
</script>

<section>
  <h2>{$_('menu.devices')}</h2>

  {#if errorKey}
    <p class="error">{$_(errorKey)}</p>
  {/if}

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

  <h3>{$_('devices.registered_section')}</h3>
  {#if $devices.length === 0}
    <p class="empty">{$_('devices.no_devices')}</p>
  {:else}
    <ul class="registered">
      {#each $devices as device (device.id)}
        <li>
          <div class="row">
            <strong>{device.alias}</strong>
            <span class="badge">{device.sync_mode}</span>
            <button on:click={() => showPlan(device.id)}>{$_('devices.preview_plan_button')}</button>
            <button on:click={() => requestSync(device.id)}>{$_('devices.sync_button')}</button>
          </div>
          {#if plansByDevice[device.id]}
            <ul class="plan">
              {#each plansByDevice[device.id] as entry (entry.track_id)}
                <li>
                  #{entry.track_id} —
                  {entry.action === 'UpToDate' ? $_('devices.up_to_date') : $_('devices.needs_sync')}
                </li>
              {/each}
            </ul>
          {/if}
        </li>
      {/each}
    </ul>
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
  ul.plan {
    margin: 0.4rem 0 0.8rem;
    padding-left: 1.2rem;
    font-size: 0.9em;
    opacity: 0.85;
  }
  .error {
    color: #e5484d;
  }
</style>
