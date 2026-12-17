<script setup>
import { ref } from 'vue'
import Icon from './Icon.vue'

const props = defineProps({ authUrl: String })
defineEmits(['run'])
const copied = ref(false)

async function copy() {
  await navigator.clipboard.writeText(props.authUrl)
  copied.value = true
}
</script>

<template>
  <div class="flex flex-col items-center gap-3 text-center">
    <p class="flex items-center gap-2 font-medium">
      <Icon name="sync" class="text-primary animate-spin [animation-direction:reverse] [animation-duration:2s]" />
      Continue in your browser
    </p>
    <div class="flex flex-wrap justify-center gap-2">
      <button type="button" class="button-text" @click="$emit('run', 'cancel_connect')">Cancel</button>
      <template v-if="authUrl">
        <button type="button" class="button-text" @click="copy">{{ copied ? 'Copied' : 'Copy link' }}</button>
        <button type="button" class="button-tonal" @click="$emit('run', 'open_sign_in')">Open browser</button>
      </template>
    </div>
  </div>
</template>
