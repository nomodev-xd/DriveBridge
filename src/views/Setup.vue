<script setup>
import { computed, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import ApiFields from '../components/ApiFields.vue'
import Collapse from '../components/Collapse.vue'
import Icon from '../components/Icon.vue'
import SignInProgress from '../components/SignInProgress.vue'

defineProps({ connecting: Boolean, authUrl: String })
const emit = defineEmits(['run'])

const clientId = ref('')
const clientSecret = ref('')
const custom = ref(false)
const applied = computed(() => !!(clientId.value.trim() && clientSecret.value.trim()))

onMounted(async () => {
  const client = await invoke('api_client')
  clientId.value = client?.id ?? ''
  clientSecret.value = client?.secret ?? ''
})

function connect() {
  emit('run', 'connect', { clientId: clientId.value, clientSecret: clientSecret.value })
}

function clear() {
  clientId.value = ''
  clientSecret.value = ''
  emit('run', 'forget_api_client')
}
</script>

<template>
  <form class="mx-auto flex w-full max-w-xs flex-1 flex-col items-center justify-center text-center" @submit.prevent="connect">
    <h1 class="text-3xl">DriveBridge</h1>
    <p class="text-on-surface-variant mt-1">Your folders, backed up to Google Drive</p>

    <div class="mt-4 w-full">
      <template v-if="connecting">
        <SignInProgress :auth-url="authUrl" @run="(command) => emit('run', command)" />
        <p v-if="applied" class="hint mt-2">Using your own API keys</p>
      </template>
      <template v-else>
        <button
          type="button"
          class="button w-full border"
          :class="applied ? 'border-secondary-container bg-secondary-container text-on-secondary-container' : 'border-outline text-primary'"
          :aria-expanded="custom"
          @click="custom = !custom"
        >
          <Icon v-if="applied" name="check" class="size-[18px]" />
          {{ applied ? 'Using your own API keys' : 'Use my own API keys (Recommended)' }}
        </button>
        <Collapse :open="custom" class="-mx-1">
          <div class="px-1 pt-2 pb-1">
            <ApiFields v-model:id="clientId" v-model:secret="clientSecret" />
            <div class="relative mt-2 flex min-h-9 items-center justify-center">
              <p class="hint">{{ applied ? 'Sign in will use these keys' : 'Fill in both fields to use your keys' }}</p>
              <button v-if="clientId || clientSecret" type="button" class="button-text absolute right-0" @click="clear">Clear</button>
            </div>
          </div>
        </Collapse>
        <button class="button-filled mt-2 w-full">Sign in with Google</button>
      </template>
    </div>
  </form>
</template>
