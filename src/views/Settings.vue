<script setup>
import { computed, ref, watch } from 'vue'
import Dialog from '../components/Dialog.vue'
import Icon from '../components/Icon.vue'
import SettingRow from '../components/SettingRow.vue'
import Switch from '../components/Switch.vue'

const props = defineProps({ status: Object })
const emit = defineEmits(['run', 'about'])

const limits = [0, 1, 2, 5, 10, 25]
const confirming = ref(false)
const mounted = computed(() => ['mounting', 'mounted'].includes(props.status.mount))
const mountText = computed(() => {
  if (props.status.mount === 'mounting') return 'Mounting...'
  if (props.status.mount === 'mounted') return props.status.mount_point
  if (props.status.mount === 'error') return props.status.mount_error
  return 'See all of Drive in your file manager. Files download only when opened.'
})
const custom = computed(() => (limits.includes(props.status.upload_limit) ? '' : props.status.upload_limit))
const typed = ref(custom.value)

watch(custom, (value) => (typed.value = value))

function applyCustom() {
  const limit = Math.min(1000, Math.max(0, Math.round(Number(typed.value) || 0)))
  if (typed.value === '') return
  if (limits.includes(limit)) typed.value = ''
  if (limit !== props.status.upload_limit) emit('run', 'set_upload_limit', { limit })
}

function signOut() {
  confirming.value = false
  emit('run', 'disconnect')
}
</script>

<template>
  <div class="flex flex-col gap-3">
    <h2 class="section">Account</h2>
    <section class="group">
      <SettingRow icon="account_circle" title="Google account">
        <template #text>
          <p class="truncate select-text">{{ status.account?.email || 'Connected' }}</p>
        </template>
        <button class="button-text" @click="confirming = true">Sign out</button>
        <button class="button-tonal" @click="$emit('run', 'open_drive')"><Icon name="open_in_new" />Open Drive</button>
      </SettingRow>
    </section>

    <h2 class="section">Syncing</h2>
    <section class="group">
      <SettingRow icon="pause" title="Pause syncing">
        <template #text>{{ status.paused ? 'Nothing is being uploaded' : 'Changes are uploaded as they happen' }}</template>
        <Switch :checked="status.paused" label="Pause syncing" @toggle="$emit('run', 'set_paused', { paused: $event })" />
      </SettingRow>
      <SettingRow icon="speed" title="Upload speed limit">
        <template #text>{{ status.upload_limit ? `Up to ${status.upload_limit} MB/s` : 'No limit' }}</template>
        <template #below>
          <div class="mt-3 flex flex-wrap gap-2">
            <button
              v-for="limit in limits"
              :key="limit"
              class="flex h-8 items-center gap-1.5 rounded-lg border px-3 font-medium"
              :class="status.upload_limit === limit ? 'border-secondary-container bg-secondary-container text-on-secondary-container pl-2' : 'border-outline-variant'"
              :aria-pressed="status.upload_limit === limit"
              @click="$emit('run', 'set_upload_limit', { limit })"
            >
              <Icon v-if="status.upload_limit === limit" name="check" class="size-[18px]" />
              {{ limit ? `${limit} MB/s` : 'Unlimited' }}
            </button>
            <label
              class="focus-within:border-primary flex h-8 items-center gap-1 rounded-lg border px-3 font-medium"
              :class="custom ? 'border-secondary-container bg-secondary-container text-on-secondary-container pl-2' : 'border-outline-variant'"
            >
              <Icon v-if="custom" name="check" class="size-[18px]" />
              <input
                v-model="typed"
                type="number"
                min="0"
                max="1000"
                class="bg-transparent text-center outline-none select-text"
                :class="typed === '' ? 'w-14' : 'w-[4ch]'"
                placeholder="Custom"
                aria-label="Custom limit in MB/s"
                @change="applyCustom"
                @keydown.enter="applyCustom"
              />
              MB/s
            </label>
          </div>
        </template>
      </SettingRow>
      <SettingRow icon="folder_open" title="Google Drive as a folder">
        <template #text>
          <p class="break-words" :class="status.mount === 'error' ? 'text-error select-text' : ''">{{ mountText }}</p>
        </template>
        <button v-if="status.mount === 'mounted'" class="button-text" @click="$emit('run', 'open_mount')">Open</button>
        <Switch :checked="mounted" label="Mount Google Drive" @toggle="$emit('run', 'set_mounted', { mounted: $event })" />
      </SettingRow>
    </section>

    <h2 class="section">Application</h2>
    <section class="group">
      <SettingRow icon="rocket_launch" title="Start at login">
        <template #text>Starts minimized to the tray</template>
        <Switch :checked="status.autostart" label="Start at login" @toggle="$emit('run', 'set_autostart', { enabled: $event })" />
      </SettingRow>
      <SettingRow icon="animation" title="Animations">
        <template #text>Motion in tabs, buttons and charts</template>
        <Switch :checked="status.animations" label="Animations" @toggle="$emit('run', 'set_animations', { enabled: $event })" />
      </SettingRow>
      <SettingRow v-if="status.update_supported" icon="update" title="Check for updates">
        <template #text>{{ status.update ? `Version ${status.update} is available` : `Once a day. This is version ${status.version}` }}</template>
        <Switch :checked="status.updates" label="Check for updates" @toggle="$emit('run', 'set_updates', { enabled: $event })" />
      </SettingRow>
      <SettingRow icon="web_asset" title="Custom title bar">
        <template #text>Turn off to use the system window frame. The window reopens.</template>
        <Switch :checked="status.custom_titlebar" label="Custom title bar" @toggle="$emit('run', 'set_custom_titlebar', { enabled: $event })" />
      </SettingRow>
    </section>

    <section class="group overflow-hidden">
      <button class="hover:bg-surface-high flex w-full items-center gap-3 p-4 text-left transition-colors" @click="$emit('about')">
        <span class="bg-secondary-container text-on-secondary-container flex size-9 shrink-0 items-center justify-center rounded-full">
          <Icon name="info" />
        </span>
        <span class="min-w-0 flex-1">
          <span class="block font-medium">About DriveBridge</span>
          <span class="hint block">Version {{ status.version }}, contributors and license</span>
        </span>
        <Icon name="chevron_right" class="text-on-surface-variant" />
      </button>
    </section>

    <Dialog v-if="confirming" title="Sign out?" @close="confirming = false">
      Syncing stops and the access token is removed from this computer. Files on Drive stay.
      <template #actions>
        <button class="button-text" @click="signOut">Sign out</button>
        <button class="button-text" @click="confirming = false">Cancel</button>
      </template>
    </Dialog>
  </div>
</template>
