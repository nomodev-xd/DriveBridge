<script setup>
import { onMounted, ref } from 'vue'

defineProps({ title: String })
const emit = defineEmits(['close'])
const dialog = ref(null)

onMounted(() => dialog.value.showModal())
</script>

<template>
  <dialog
    ref="dialog"
    class="bg-surface-high text-on-surface m-auto w-[min(30rem,90vw)] rounded-[1.75rem] p-6 backdrop:bg-black/50"
    @cancel.prevent="emit('close')"
  >
    <h2 class="mb-4 text-xl">{{ title }}</h2>
    <div class="text-on-surface-variant mb-6 break-words">
      <slot />
    </div>
    <div class="flex flex-row-reverse flex-wrap justify-start gap-2">
      <slot name="actions" />
    </div>
  </dialog>
</template>
