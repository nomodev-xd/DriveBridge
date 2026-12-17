<script>
let cached = null
</script>

<script setup>
import { computed, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import Icon from '../components/Icon.vue'

const props = defineProps({ status: Object })
const emit = defineEmits(['run', 'back'])

const contributors = ref(cached)
const failed = ref(false)
const repository = computed(() => props.status.repository)

const links = computed(() => [
  { icon: 'code', title: 'Source code', text: repository.value.replace('https://', ''), url: repository.value },
  { icon: 'bug_report', title: 'Report a problem', text: 'Open an issue on GitHub', url: `${repository.value}/issues/new` },
  { icon: 'update', title: "What's new", text: `Release notes for version ${props.status.version}`, url: `${repository.value}/releases/tag/v${props.status.version}` },
  { icon: 'gavel', title: 'MIT License', text: 'Free to use, change and share', url: `${repository.value}/blob/master/LICENSE` }
])

const credits = [
  { name: 'rclone', license: 'MIT', url: 'https://github.com/rclone/rclone' },
  { name: 'Tauri', license: 'MIT or Apache 2.0', url: 'https://github.com/tauri-apps/tauri' },
  { name: 'Vue', license: 'MIT', url: 'https://github.com/vuejs/core' },
  { name: 'Material Symbols', license: 'Apache 2.0', url: 'https://github.com/google/material-design-icons' },
  ...(navigator.userAgent.includes('Windows') ? [{ name: 'WinFsp', license: 'GPL 3.0 with FLOSS exception', url: 'https://github.com/winfsp/winfsp' }] : [])
]

function open(url) {
  emit('run', 'open_link', { url })
}

async function load() {
  failed.value = false
  try {
    cached = await invoke('contributors')
    contributors.value = cached
  } catch {
    failed.value = true
  }
}

onMounted(() => cached || load())
</script>

<template>
  <div class="flex flex-col gap-3">
    <div>
      <button class="button-text pl-2" @click="$emit('back')"><Icon name="arrow_back" />Settings</button>
    </div>

    <section class="card flex items-center gap-4">
      <span class="bg-primary-container text-on-primary-container flex size-16 shrink-0 items-center justify-center rounded-2xl">
        <Icon name="cloud_sync" class="size-10" />
      </span>
      <div class="min-w-0">
        <h1 class="text-xl">DriveBridge</h1>
        <p class="hint">Version {{ status.version }}. Backs up your folders to Google Drive.</p>
      </div>
    </section>

    <section class="group overflow-hidden">
      <button v-for="link in links" :key="link.title" class="hover:bg-surface-high flex w-full items-center gap-3 p-4 text-left transition-colors" @click="open(link.url)">
        <span class="bg-secondary-container text-on-secondary-container flex size-9 shrink-0 items-center justify-center rounded-full">
          <Icon :name="link.icon" />
        </span>
        <span class="min-w-0 flex-1">
          <span class="block font-medium">{{ link.title }}</span>
          <span class="hint block truncate">{{ link.text }}</span>
        </span>
        <Icon name="open_in_new" class="text-on-surface-variant size-[18px]" />
      </button>
    </section>

    <h2 class="section">Contributors</h2>
    <section class="card">
      <div v-if="contributors?.length" class="grid grid-cols-[repeat(auto-fill,minmax(11rem,1fr))] gap-1">
        <button
          v-for="person in contributors"
          :key="person.login"
          class="hover:bg-surface-high flex min-w-0 items-center gap-3 rounded-2xl p-2 text-left transition-colors"
          @click="open(person.html_url)"
        >
          <img :src="`${person.avatar_url}&s=80`" alt="" class="bg-surface-highest size-10 shrink-0 rounded-full" />
          <span class="min-w-0">
            <span class="block truncate font-medium">{{ person.login }}</span>
            <span class="hint block">{{ person.contributions }} {{ person.contributions === 1 ? 'commit' : 'commits' }}</span>
          </span>
        </button>
      </div>
      <div v-else-if="failed" class="flex items-center gap-3">
        <p class="hint flex-1">Contributors could not be loaded. Check your connection.</p>
        <button class="button-text" @click="load">Try again</button>
      </div>
      <p v-else-if="contributors" class="hint">No contributors yet.</p>
      <p v-else class="hint">Loading...</p>
    </section>

    <h2 class="section">Built with</h2>
    <section class="group overflow-hidden">
      <button v-for="credit in credits" :key="credit.name" class="hover:bg-surface-high flex w-full items-center gap-3 px-4 py-3 text-left transition-colors" @click="open(credit.url)">
        <span class="min-w-0 flex-1 font-medium">{{ credit.name }}</span>
        <span class="hint">{{ credit.license }}</span>
        <Icon name="open_in_new" class="text-on-surface-variant size-[18px]" />
      </button>
    </section>

    <p class="hint text-center">Copyright 2026 nomodev-xd</p>
  </div>
</template>
