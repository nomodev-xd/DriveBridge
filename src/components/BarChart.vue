<script setup>
import { computed, ref } from 'vue'
import { day, files, size } from '../format'

const props = defineProps({ days: Array })
const selected = ref(null)

const peak = computed(() => Math.max(1, ...props.days.map((item) => item.bytes)))
const active = computed(() => (selected.value === null ? null : props.days[selected.value]))
const position = computed(() => ((selected.value + 0.5) / props.days.length) * 100)
const total = computed(() => props.days.reduce((sum, item) => sum + item.bytes, 0))

function height(item) {
  return item.files ? `${Math.max(4, (item.bytes / peak.value) * 100)}%` : '2px'
}
</script>

<template>
  <div>
    <p class="hint mb-2">{{ size(total) }} in the last {{ days.length }} days</p>
    <div class="relative flex h-24 items-end gap-0.5" @mouseleave="selected = null">
      <Transition name="fade">
        <div
          v-if="active"
          role="status"
          class="bg-surface-highest text-on-surface border-outline-variant border pointer-events-none absolute z-10 mb-1 rounded-lg px-3 py-1.5 text-xs whitespace-nowrap shadow-lg"
          :style="{ left: `${position}%`, bottom: height(active), translate: `-${position}% 0` }"
        >
          <p class="font-medium">{{ day(active.start) }}</p>
          <p>{{ size(active.bytes) }}, {{ files(active.files) }}</p>
        </div>
      </Transition>
      <button
        v-for="(item, index) in days"
        :key="item.start"
        type="button"
        data-plain
        class="flex h-full flex-1 items-end"
        :aria-label="`${day(item.start)}: ${size(item.bytes)}`"
        @mouseenter="selected = index"
        @focus="selected = index"
        @blur="selected = null"
      >
        <span
          class="grow-up ease-emphasized w-full rounded-t transition-all duration-300"
          :class="item.files ? (selected === index ? 'bg-on-surface' : 'bg-primary') : 'bg-outline-variant'"
          :style="{ height: height(item), animationDelay: `${index * 25}ms` }"
        />
      </button>
    </div>
    <div class="hint mt-1 flex justify-between">
      <span>{{ day(days[0].start) }}</span>
      <span>Today</span>
    </div>
  </div>
</template>
