<script setup>
import Icon from './Icon.vue'

defineProps({ icon: String, title: String })
</script>

<template>
  <div class="flex items-start gap-3 p-4">
    <span class="bg-secondary-container text-on-secondary-container flex size-9 shrink-0 items-center justify-center rounded-full">
      <Icon :name="icon" />
    </span>
    <div class="min-w-0 flex-1">
      <div class="flex min-h-9 items-center gap-3">
        <div class="min-w-0 flex-1">
          <p class="font-medium">{{ title }}</p>
          <div class="hint">
            <slot name="text" />
          </div>
        </div>
        <slot />
      </div>
      <slot name="below" />
    </div>
  </div>
</template>
