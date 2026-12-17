<script setup>
import { computed } from 'vue'
import { size } from '../format'

const props = defineProps({ rows: Array })
const peak = computed(() => Math.max(1, ...props.rows.map((row) => row.bytes)))
</script>

<template>
  <ul class="flex flex-col gap-3">
    <li v-for="row in rows" :key="row.label">
      <div class="mb-1 flex justify-between gap-3">
        <span class="truncate">{{ row.label }}</span>
        <span class="text-on-surface-variant shrink-0">{{ size(row.bytes) }}</span>
      </div>
      <div class="h-2">
        <div class="grow-right bg-primary ease-emphasized h-full rounded-full transition-all duration-500" :style="{ width: `${(row.bytes / peak) * 100}%` }" />
      </div>
    </li>
  </ul>
</template>
