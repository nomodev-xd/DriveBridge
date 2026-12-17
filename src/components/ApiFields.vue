<script setup>
import { ref } from 'vue'
import Icon from './Icon.vue'

const id = defineModel('id', { type: String })
const secret = defineModel('secret', { type: String })
const visible = ref(false)
</script>

<template>
  <div class="flex flex-col gap-2 text-left">
    <input v-model="id" class="field" placeholder="Client ID" aria-label="Client ID" spellcheck="false" autocomplete="off" />
    <div class="relative">
      <input
        v-model="secret"
        class="field pr-12"
        :type="visible ? 'text' : 'password'"
        placeholder="Client secret"
        aria-label="Client secret"
        spellcheck="false"
        autocomplete="off"
      />
      <span class="absolute inset-y-0 right-1 flex items-center">
        <button
          type="button"
          class="text-on-surface-variant flex size-8 items-center justify-center rounded-full"
          :aria-label="visible ? 'Hide the client secret' : 'Show the client secret'"
          @click="visible = !visible"
        >
          <Icon :name="visible ? 'visibility_off' : 'visibility'" class="size-[18px]" />
        </button>
      </span>
    </div>
  </div>
</template>
