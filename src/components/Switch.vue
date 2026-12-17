<script setup>
import Icon from './Icon.vue'

defineProps({ checked: Boolean, disabled: Boolean, label: String })
defineEmits(['toggle'])
</script>

<template>
  <button
    type="button"
    role="switch"
    :aria-checked="checked"
    :aria-label="label"
    :disabled="disabled"
    class="group relative h-8 w-13 shrink-0 rounded-full border-2 transition-colors duration-300 disabled:opacity-40"
    :class="checked ? 'border-primary bg-primary' : 'border-outline bg-surface-highest'"
    @click="$emit('toggle', !checked)"
  >
    <span
      class="ease-emphasized absolute top-1/2 flex -translate-y-1/2 items-center justify-center rounded-full transition-all duration-300"
      :class="
        checked
          ? 'bg-on-primary text-primary left-5.5 size-6 group-enabled:group-active:left-5 group-enabled:group-active:size-7'
          : 'bg-outline left-1.5 size-4 group-enabled:group-active:left-0 group-enabled:group-active:size-7'
      "
    >
      <Icon name="check" class="size-4 transition-opacity" :class="checked ? 'opacity-100' : 'opacity-0'" />
    </span>
  </button>
</template>
