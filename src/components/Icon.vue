<script>
const files = import.meta.glob(
  '/node_modules/@material-symbols/svg-400/rounded/{add,check_circle,cloud_done,cloud_off,cloud_sync,cloud_upload,delete,description,desktop_windows,download,error,folder,folder_open,history,home,image,keyboard_arrow_down,music_note,open_in_new,pause,play_arrow,settings,sync,movie,warning,close,remove,crop_square,speed,rocket_launch,web_asset,account_circle,check,visibility,visibility_off,block,animation,update,info,arrow_back,code,bug_report,gavel,chevron_right}.svg',
  { query: '?raw', import: 'default', eager: true }
)

const icons = Object.fromEntries(Object.entries(files).map(([path, svg]) => [path.split('/').pop().slice(0, -4), svg]))
</script>

<script setup>
defineProps({ name: String })
</script>

<template>
  <span class="inline-flex size-5 shrink-0 [&>svg]:size-full [&>svg]:fill-current" aria-hidden="true" v-html="icons[name]" />
</template>
