<script setup>
defineProps({ open: Boolean })
</script>

<template>
  <div
    class="ease-emphasized grid transition-[grid-template-rows,opacity] duration-300"
    :class="open ? 'grid-rows-[1fr] opacity-100' : 'grid-rows-[0fr] opacity-0'"
    :inert="!open"
  >
    <div class="min-h-0 overflow-hidden">
      <slot />
    </div>
  </div>
</template>
