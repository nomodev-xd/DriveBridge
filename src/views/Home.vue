<script setup>
import { computed, ref, watch } from 'vue'
import BarChart from '../components/BarChart.vue'
import Breakdown from '../components/Breakdown.vue'
import Collapse from '../components/Collapse.vue'
import Icon from '../components/Icon.vue'
import StorageRing from '../components/StorageRing.vue'
import { ago, count, dailyUploads, duration, size } from '../format'

const props = defineProps({ status: Object, now: Number, accountError: String })
defineEmits(['run', 'show'])

const enabled = computed(() => props.status.folders.filter((folder) => folder.enabled && folder.exists))
const days = computed(() => dailyUploads(props.status.history.hours, props.now))
const today = computed(() => days.value.at(-1))
const lastSync = computed(() => Math.max(0, ...props.status.folders.map((folder) => folder.last_sync ?? 0)))

const legend = computed(() => {
  const account = props.status.account
  if (!account) return []
  return [
    { label: 'Drive', bytes: account.used, color: 'bg-primary' },
    { label: 'Gmail and Photos', bytes: account.other, color: 'bg-tertiary' },
    { label: 'Trash', bytes: account.trashed, color: 'bg-outline' }
  ]
})

const headline = computed(() => {
  const { paused, folders } = props.status
  if (paused) return { text: 'Syncing paused', icon: 'pause', tone: 'bg-surface-high' }
  const tone = 'bg-primary-container text-on-primary-container'
  const syncing = folders.find((folder) => folder.state === 'syncing')
  if (syncing) return { text: `Syncing ${syncing.name}`, icon: 'sync', tone, busy: true }
  if (folders.some((folder) => folder.state === 'error')) {
    return { text: 'Some folders could not sync', icon: 'warning', tone: 'bg-error-container text-on-error-container', failed: true }
  }
  if (folders.some((folder) => folder.state === 'pending')) return { text: 'Waiting to sync', icon: 'cloud_upload', tone }
  if (!folders.length) return { text: 'No folders yet', icon: 'cloud_off', tone, empty: true }
  if (!enabled.value.length) return { text: 'All folders are turned off', icon: 'cloud_off', tone, empty: true }
  return { text: 'Everything is up to date', icon: 'cloud_done', tone }
})

const progress = ref(props.status.progress)

watch(
  () => props.status.progress,
  (value) => value && (progress.value = value)
)

const percent = computed(() => (progress.value?.total ? Math.min(100, (progress.value.bytes / progress.value.total) * 100) : 0))

const total = computed(() => ({
  files: enabled.value.reduce((sum, folder) => sum + folder.stats.files, 0),
  bytes: enabled.value.reduce((sum, folder) => sum + folder.stats.bytes, 0)
}))

const tiles = computed(() => [
  { label: 'Total size', value: size(total.value.bytes) },
  { label: 'Files', value: count(total.value.files) },
  { label: 'Sent today', value: size(today.value.bytes) },
  { label: 'Files today', value: count(today.value.files) }
])

const byFolder = computed(() =>
  enabled.value
    .map((folder) => ({ label: folder.name, bytes: folder.stats.bytes }))
    .sort((first, second) => second.bytes - first.bytes)
)

const byType = computed(() =>
  ['Images', 'Videos', 'Audio', 'Documents', 'Other']
    .map((label, index) => ({ label, bytes: enabled.value.reduce((sum, folder) => sum + folder.stats.kinds[index], 0) }))
    .filter((row) => row.bytes > 0)
    .sort((first, second) => second.bytes - first.bytes)
)
</script>

<template>
  <div class="flex flex-col gap-3">
    <section class="card flex items-center gap-4">
      <StorageRing :account="status.account" />
      <div class="flex min-w-0 flex-1 flex-col gap-1">
        <p class="truncate text-xl leading-6">{{ status.account?.name || 'Google Drive' }}</p>
        <p class="text-on-surface-variant truncate select-text">
          {{ status.account?.email || (status.account ? 'Connected' : 'Loading account...') }}
        </p>
        <p v-if="status.account" class="font-medium">
          <template v-if="status.account.total">{{ size(status.account.free ?? 0) }} free of {{ size(status.account.total) }}</template>
          <template v-else>{{ size(status.account.used) }} used, unlimited storage</template>
        </p>
        <ul class="hint flex flex-wrap gap-x-4 gap-y-1">
          <li v-for="item in legend" :key="item.label" class="flex items-center gap-2">
            <span class="size-2 rounded-full" :class="item.color" />{{ item.label }}<span class="text-on-surface">{{ size(item.bytes) }}</span>
          </li>
        </ul>
        <p v-if="accountError" class="text-error line-clamp-3 text-xs break-words select-text">{{ accountError }}</p>
      </div>
      <div class="flex shrink-0 flex-col gap-2">
        <button class="button-tonal" @click="$emit('run', 'open_drive')"><Icon name="open_in_new" />Open Drive</button>
        <Transition name="fade">
          <button v-if="status.mount === 'mounted'" class="button-tonal" @click="$emit('run', 'open_mount')">
            <Icon name="folder_open" />Open folder
          </button>
        </Transition>
      </div>
    </section>

    <Transition name="fade">
      <section v-if="status.update" class="border-outline-variant flex items-center gap-3 rounded-2xl border p-4">
        <span class="bg-secondary-container text-on-secondary-container flex size-9 shrink-0 items-center justify-center rounded-full">
          <Icon name="update" />
        </span>
        <p class="min-w-0 flex-1 truncate font-medium">DriveBridge {{ status.update }} is available</p>
        <button class="button-filled" :disabled="status.updating" @click="$emit('run', 'install_update')">
          {{ status.updating ? 'Updating...' : 'Update and restart' }}
        </button>
      </section>
    </Transition>

    <section class="rounded-2xl p-4 transition-colors duration-500" :class="headline.tone">
      <div class="flex items-center gap-3">
        <Icon :name="headline.icon" class="size-6" :class="{ 'animate-spin [animation-direction:reverse] [animation-duration:2s]': headline.busy }" />
        <div class="min-w-0 flex-1">
          <p class="truncate text-base font-medium">{{ headline.text }}</p>
          <p v-if="lastSync" class="truncate text-xs opacity-80">Last completed {{ ago(lastSync, now) }}</p>
        </div>
        <button v-if="status.paused" class="button-filled" @click="$emit('run', 'set_paused', { paused: false })">
          <Icon name="play_arrow" />Resume
        </button>
        <template v-else-if="headline.empty">
          <button v-if="status.folders.length" class="button bg-surface/60" @click="$emit('show', 'folders')">Show folders</button>
          <button v-else class="button-filled" @click="$emit('run', 'add_folder')"><Icon name="add" />Add folder</button>
        </template>
        <template v-else>
          <button v-if="headline.failed" class="button-text text-on-error-container" @click="$emit('show', 'activity')">Details</button>
          <button class="button bg-surface/60" @click="$emit('run', 'set_paused', { paused: true })"><Icon name="pause" />Pause</button>
          <button :class="headline.failed ? 'button bg-surface/60' : 'button-filled'" @click="$emit('run', 'sync_now')"><Icon name="sync" />Sync now</button>
        </template>
      </div>
      <Collapse :open="!!status.progress">
        <div v-if="progress" class="pt-4">
          <div class="bg-surface/60 h-1 overflow-hidden rounded-full">
            <div v-if="progress.total" class="bg-primary ease-emphasized h-full rounded-full transition-all duration-700" :style="{ width: `${percent}%` }" />
            <div v-else class="indeterminate bg-primary h-full w-2/5 rounded-full" />
          </div>
          <p v-if="progress.total" class="mt-2 text-xs tabular-nums">
            {{ size(progress.bytes) }} of {{ size(progress.total) }}, {{ progress.files }}/{{ progress.total_files }} files,
            {{ size(progress.speed) }}/s<template v-if="progress.eta != null">, {{ duration(progress.eta) }} left</template>
          </p>
          <p v-else class="mt-2 text-xs">Comparing files...</p>
          <p v-if="progress.file" class="truncate text-xs opacity-80">{{ progress.file }}</p>
        </div>
      </Collapse>
    </section>

    <section class="grid grid-cols-4 gap-3">
      <div v-for="tile in tiles" :key="tile.label" class="card">
        <p class="hint truncate">{{ tile.label }}</p>
        <p class="truncate text-xl">{{ tile.value }}</p>
      </div>
    </section>

    <section class="card">
      <h2 class="title mb-1">Uploads</h2>
      <BarChart :days="days" />
    </section>

    <div v-if="total.bytes" class="grid grid-cols-2 items-start gap-3">
      <section class="card">
        <h2 class="title">Size by folder</h2>
        <Breakdown :rows="byFolder" />
      </section>

      <section v-if="byType.length" class="card">
        <h2 class="title">Size by file type</h2>
        <Breakdown :rows="byType" />
      </section>
    </div>
  </div>
</template>
