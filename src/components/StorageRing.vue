<script setup>
import { computed, onMounted, ref, watch } from 'vue'

const props = defineProps({ account: Object })
const radius = 64
const length = 2 * Math.PI * radius
const broken = ref(false)
const drawn = ref(document.documentElement.classList.contains('visited'))

onMounted(() => requestAnimationFrame(() => requestAnimationFrame(() => (drawn.value = true))))

watch(
  () => props.account?.photo,
  () => (broken.value = false)
)

const segments = computed(() => {
  const account = props.account
  if (!account?.total) return []
  let offset = 0
  return [
    [account.used, 'stroke-primary'],
    [account.other, 'stroke-tertiary'],
    [account.trashed, 'stroke-outline']
  ]
    .filter(([bytes]) => bytes > 0)
    .map(([bytes, color]) => {
      const share = Math.min(1, bytes / account.total) * length
      const segment = { color, dash: `${Math.max(1, share - 2)} ${length}`, offset: -offset }
      offset += share
      return segment
    })
})

const percent = computed(() => {
  const account = props.account
  if (!account?.total) return null
  return Math.round(((account.total - (account.free ?? 0)) / account.total) * 100)
})
</script>

<template>
  <div class="relative mb-1 size-32 shrink-0">
    <svg viewBox="0 0 144 144" class="size-full -rotate-90" role="img" :aria-label="`Storage ${percent ?? 0}% used`">
      <circle cx="72" cy="72" :r="radius" fill="none" stroke-width="10" class="stroke-surface-highest" />
      <circle
        v-for="segment in segments"
        :key="segment.color"
        cx="72"
        cy="72"
        :r="radius"
        fill="none"
        stroke-width="10"
        :class="segment.color"
        class="ease-emphasized transition-[stroke-dasharray] duration-1000"
        :stroke-dasharray="drawn ? segment.dash : `0 ${length}`"
        :stroke-dashoffset="segment.offset"
      />
    </svg>
    <div class="bg-primary-container text-on-primary-container absolute inset-4 flex items-center justify-center overflow-hidden rounded-full text-4xl">
      <img
        v-if="account?.photo && !broken"
        :src="account.photo"
        alt=""
        referrerpolicy="no-referrer"
        class="size-full object-cover"
        @error="broken = true"
      />
      <span v-else>{{ account?.name?.[0] || 'G' }}</span>
    </div>
    <span v-if="percent !== null" class="bg-inverse-surface text-inverse-on-surface absolute -bottom-1 left-1/2 -translate-x-1/2 rounded-full px-2 py-0.5 text-xs font-medium">
      {{ percent }}%
    </span>
  </div>
</template>
