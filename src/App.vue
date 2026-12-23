<script setup>
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import Dialog from './components/Dialog.vue'
import Icon from './components/Icon.vue'
import { applyTheme } from './theme'
import About from './views/About.vue'
import Activity from './views/Activity.vue'
import Folders from './views/Folders.vue'
import Home from './views/Home.vue'
import Settings from './views/Settings.vue'
import Setup from './views/Setup.vue'

const tabs = [
  { id: 'home', label: 'Home', icon: 'home' },
  { id: 'folders', label: 'Folders', icon: 'folder' },
  { id: 'activity', label: 'Activity', icon: 'history' },
  { id: 'settings', label: 'Settings', icon: 'settings' }
]

const controls = [
  { label: 'Minimize', glyph: () => 'M0 5.5h10', action: () => getCurrentWindow().minimize() },
  {
    label: 'Maximize',
    glyph: () => (maximized.value ? 'M0.5 2.5h7v7h-7z M2.5 2.5v-2h7v7h-2' : 'M0.5 0.5h9v9h-9z'),
    action: () => getCurrentWindow().toggleMaximize()
  },
  { label: 'Close', glyph: () => 'M0 0l10 10M10 0l-10 10', action: () => getCurrentWindow().close() }
]

const darkMode = window.matchMedia('(prefers-color-scheme: dark)')
const windows = navigator.userAgent.includes('Windows')
const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)')
const status = ref(null)
const tab = ref('home')
const content = ref(null)
const toast = ref('')
const ignored = ref(null)
const deleting = ref(false)
const accountError = ref('')
const now = ref(Date.now())
const maximized = ref(false)
const direction = ref('forward')
const timers = []
let accent = '#1a73e8'
let unlisten
let unlistenNotice
let unlistenProgress
let unlistenIgnored
let unlistenResize
let toastTimer

applyTheme(accent, darkMode.matches)

function showTheme() {
  const root = document.documentElement
  root.classList.add('theming')
  applyTheme(accent, darkMode.matches)
  requestAnimationFrame(() => requestAnimationFrame(() => root.classList.remove('theming')))
}

async function refreshTheme() {
  accent = (await invoke('accent_color')) || accent
  showTheme()
}

async function run(command, args) {
  toast.value = ''
  clearTimeout(toastTimer)
  try {
    await invoke(command, args)
    return true
  } catch (error) {
    announce(String(error))
    return false
  }
}

function announce(text) {
  clearTimeout(toastTimer)
  toast.value = text
  toastTimer = setTimeout(() => (toast.value = ''), 8000)
}

async function removeIgnored() {
  deleting.value = true
  if (await run('delete_ignored')) {
    ignored.value = null
    announce('Skipped items were moved to the Drive trash')
  }
  deleting.value = false
}

async function refreshStatus() {
  status.value = await invoke('get_status')
}

function recheck() {
  run('sync_now')
  refreshStatus()
}

async function refreshAccount() {
  try {
    await invoke('refresh_account')
    accountError.value = ''
  } catch (error) {
    accountError.value = String(error)
  }
}

const position = (id) => (id === 'about' ? tabs.length : tabs.findIndex((item) => item.id === id))
const tabIndex = computed(() => Math.min(position(tab.value), tabs.length - 1))
const current = computed(() => tabs[tabIndex.value].id)

const lastSync = computed(() => Math.max(0, ...(status.value?.folders.map((folder) => folder.last_sync ?? 0) ?? [])))

watch(
  () => !windows && status.value?.custom_titlebar && !maximized.value,
  (rounded) => document.documentElement.classList.toggle('rounded-window', !!rounded)
)

function applyMotion() {
  const still = status.value?.animations === false || reducedMotion.matches
  document.documentElement.classList.toggle('still', still)
}

watch(() => status.value?.animations, applyMotion, { immediate: true })

watch(
  () => status.value?.connected,
  (connected) => {
    tab.value = 'home'
    if (connected) refreshAccount()
  }
)
watch(lastSync, (value) => value && refreshAccount())
watch(tab, (next, previous) => {
  direction.value = position(next) > position(previous) ? 'forward' : 'back'
  if (content.value) content.value.scrollTop = 0
  document.documentElement.classList.add('visited')
})

function shortcut(event) {
  const item = event.ctrlKey && tabs[Number(event.key) - 1]
  if (item && status.value?.connected) tab.value = item.id
}

onMounted(async () => {
  unlisten = await listen('status', (event) => (status.value = event.payload))
  unlistenNotice = await listen('notice', (event) => announce(event.payload))
  unlistenProgress = await listen('progress', (event) => status.value && (status.value.progress = event.payload))
  unlistenIgnored = await listen('ignored', (event) => (ignored.value = event.payload))
  await refreshStatus()
  refreshTheme()
  window.addEventListener('focus', refreshTheme)
  window.addEventListener('keydown', shortcut)
  darkMode.addEventListener('change', showTheme)
  reducedMotion.addEventListener('change', applyMotion)
  timers.push(setInterval(() => (now.value = Date.now()), 30000))
  timers.push(setInterval(() => status.value?.connected && refreshAccount(), 600000))
  unlistenResize = await getCurrentWindow().onResized(async () => (maximized.value = await getCurrentWindow().isMaximized()))
})

onUnmounted(() => {
  unlisten?.()
  unlistenNotice?.()
  unlistenProgress?.()
  unlistenIgnored?.()
  unlistenResize?.()
  window.removeEventListener('focus', refreshTheme)
  window.removeEventListener('keydown', shortcut)
  darkMode.removeEventListener('change', showTheme)
  reducedMotion.removeEventListener('change', applyMotion)
  timers.forEach(clearInterval)
})
</script>

<template>
  <div v-if="status" class="flex h-full flex-col">
    <header
      v-if="status.custom_titlebar || (status.rclone && status.connected)"
      data-tauri-drag-region
      class="flex shrink-0 items-center gap-2 p-2"
      :class="status.connected ? 'border-outline-variant border-b' : ''"
    >
      <span v-if="status.custom_titlebar && status.connected" class="pointer-events-none flex size-9 items-center justify-center">
        <Icon name="cloud_sync" class="text-primary" />
      </span>
      <nav v-if="status.rclone && status.connected" class="relative flex gap-1" role="tablist">
        <span
          class="bg-secondary-container absolute inset-y-0 rounded-full"
          :class="direction === 'forward' ? 'tab-forward' : 'tab-back'"
          :style="{ left: `${tabIndex * 7.25}rem`, right: `${(tabs.length - 1 - tabIndex) * 7.25}rem` }"
          aria-hidden="true"
        />
        <button
          v-for="item in tabs"
          :key="item.id"
          role="tab"
          data-plain
          :aria-selected="current === item.id"
          class="flex h-9 w-28 items-center justify-center gap-2 rounded-full font-medium transition-colors duration-300"
          :class="current === item.id ? 'text-on-secondary-container' : 'text-on-surface-variant hover:text-on-surface'"
          @click="tab = item.id"
        >
          <Icon :name="item.icon" class="size-[18px]" />
          {{ item.label }}
        </button>
      </nav>
      <div data-tauri-drag-region class="flex-1 self-stretch" />
      <div v-if="status.custom_titlebar" class="-my-2 -mr-2 flex">
        <button
          v-for="control in controls"
          :key="control.label"
          type="button"
          data-plain
          :aria-label="control.label"
          :title="control.label"
          class="text-on-surface flex h-[52px] w-[46px] items-center justify-center transition-colors"
          :class="control.label === 'Close' ? 'hover:bg-error hover:text-on-error' : 'hover:bg-on-surface/10'"
          @click="control.action"
        >
          <svg viewBox="0 0 10 10" class="size-2.5 overflow-visible" fill="none" stroke="currentColor" aria-hidden="true">
            <path :d="control.glyph()" vector-effect="non-scaling-stroke" />
          </svg>
        </button>
      </div>
    </header>

    <main ref="content" class="flex-1 overflow-x-hidden overflow-y-scroll py-4 pr-2 pl-4">
      <div class="mx-auto flex min-h-full max-w-5xl flex-col">
        <section v-if="!status.rclone" class="card m-auto flex w-full max-w-md flex-col gap-3">
          <template v-if="status.rclone_version">
            <h1 class="text-xl">rclone is too old</h1>
            <p class="text-on-surface-variant">
              DriveBridge needs rclone {{ status.rclone_minimum }} or newer. This computer has {{ status.rclone_version }}. Update it and
              check again.
            </p>
            <code class="bg-surface-highest rounded-2xl p-3 text-xs select-text">curl https://rclone.org/install.sh | sudo bash</code>
          </template>
          <template v-else>
            <h1 class="text-xl">rclone is required</h1>
            <p class="text-on-surface-variant">DriveBridge uses rclone to talk to Google Drive. Install it and check again.</p>
            <code class="bg-surface-highest rounded-2xl p-3 text-xs select-text">
              Arch: sudo pacman -S rclone<br />Debian, Ubuntu: sudo apt install rclone<br />Fedora: sudo dnf install rclone
            </code>
          </template>
          <button class="button-filled" @click="recheck">Check again</button>
        </section>
        <Setup v-else-if="!status.connected" :connecting="status.connecting" :auth-url="status.auth_url" @run="run" />
        <div v-else :key="tab" class="flex flex-1 flex-col" :class="direction">
            <Home v-if="tab === 'home'" :status="status" :now="now" :account-error="accountError" @run="run" @show="tab = $event" />
            <Folders v-else-if="tab === 'folders'" :folders="status.folders" :host="status.host" :now="now" :run="run" />
            <Activity v-else-if="tab === 'activity'" :recent="status.history.recent" :folders="status.folders" :now="now" />
            <About v-else-if="tab === 'about'" :status="status" @run="run" @back="tab = 'settings'" />
            <Settings v-else :status="status" @run="run" @about="tab = 'about'" />
        </div>
      </div>
    </main>

    <Dialog v-if="ignored" title="Delete skipped items from Drive?" @close="deleting || (ignored = null)">
      <p>These items are already on Google Drive, but your skip list now excludes them.</p>
      <ul class="bg-surface-highest mt-3 rounded-2xl p-3 font-mono text-xs select-text">
        <li v-for="item in ignored.items" :key="item" class="truncate">{{ item }}</li>
        <li v-if="ignored.total > ignored.items.length" class="text-on-surface-variant">and {{ ignored.total - ignored.items.length }} more</li>
      </ul>
      <p class="mt-3">They move to the Drive trash. Files on this computer are never touched.</p>
      <template #actions>
        <button class="button-text text-error" :disabled="deleting" @click="removeIgnored">{{ deleting ? 'Deleting' : 'Delete from Drive' }}</button>
        <button class="button-text" :disabled="deleting" @click="ignored = null">Keep them</button>
      </template>
    </Dialog>

    <Transition name="rise">
      <div v-if="toast" role="alert" class="bg-surface-highest text-on-surface border-outline-variant border fixed right-4 bottom-4 z-10 flex max-w-md items-center gap-2 rounded-2xl py-2 pr-2 pl-4 shadow-lg">
        <p class="min-w-0 flex-1 break-words select-text">{{ toast }}</p>
        <button type="button" aria-label="Dismiss" class="flex size-9 shrink-0 items-center justify-center rounded-full" @click="toast = ''">
          <Icon name="close" class="size-[18px]" />
        </button>
      </div>
    </Transition>
  </div>
</template>
