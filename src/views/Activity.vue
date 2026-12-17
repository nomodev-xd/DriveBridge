<script setup>
import Icon from '../components/Icon.vue'
import { ago, size } from '../format'

defineProps({ recent: Array, folders: Array, now: Number })
</script>

<template>
  <div class="flex flex-1 flex-col gap-3">
    <section v-for="folder in folders.filter((item) => item.error)" :key="folder.id" class="bg-error-container text-on-error-container flex gap-3 rounded-2xl p-4">
      <Icon name="warning" />
      <div class="min-w-0 flex-1">
        <p class="font-medium">{{ folder.name }} could not sync</p>
        <p class="text-xs break-words select-text">{{ folder.error }}</p>
      </div>
    </section>

    <section v-if="recent.length" class="card pb-2">
      <h2 class="title mb-1">Recent files</h2>
      <TransitionGroup name="list" tag="ul" class="divide-outline-variant relative flex flex-col divide-y">
        <li v-for="entry in recent" :key="`${entry.time} ${entry.folder}/${entry.path} ${entry.removed}`" class="flex items-center gap-3 py-2" :title="entry.path">
          <Icon :name="entry.removed ? 'delete' : 'check_circle'" :class="entry.removed ? 'text-on-surface-variant' : 'text-primary'" />
          <span class="min-w-0 flex-1">
            <span class="block truncate">{{ entry.path.split('/').pop() }}</span>
            <span class="hint block truncate">
              {{ entry.removed ? 'Removed from' : 'Uploaded to' }} {{ entry.folder
              }}<template v-if="!entry.removed">, {{ size(entry.size) }}</template>
            </span>
          </span>
          <span class="hint shrink-0">{{ ago(entry.time, now) }}</span>
        </li>
      </TransitionGroup>
    </section>

    <div v-else class="flex flex-1 flex-col items-center justify-center gap-3 text-center">
      <span class="bg-secondary-container text-on-secondary-container flex size-16 items-center justify-center rounded-full">
        <Icon name="history" class="size-8" />
      </span>
      <p class="text-base font-medium">No activity yet</p>
      <p class="hint">Uploaded files will show up here.</p>
    </div>
  </div>
</template>
