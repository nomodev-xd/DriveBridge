<script setup>
import { ref } from 'vue'
import Collapse from '../components/Collapse.vue'
import Dialog from '../components/Dialog.vue'
import Icon from '../components/Icon.vue'
import Switch from '../components/Switch.vue'
import { ago, files, size } from '../format'

const props = defineProps({ folders: Array, host: String, now: Number, run: Function })

const icons = { Desktop: 'desktop_windows', Documents: 'description', Downloads: 'download', Music: 'music_note', Pictures: 'image', Videos: 'movie' }
const open = ref(null)
const removing = ref(null)
const mirroring = ref(null)
const busy = ref(false)
const opening = ref(false)

async function editIgnore() {
  opening.value = true
  await props.run('edit_ignore')
  opening.value = false
}

function update(folder, changes) {
  props.run('update_folder', { id: folder.id, enabled: folder.enabled, mirror: folder.mirror, ...changes })
}

function choose(folder, mirror) {
  if (folder.mirror === mirror) return
  if (mirror) mirroring.value = folder
  else update(folder, { mirror })
}

function confirmMirror() {
  update(mirroring.value, { mirror: true })
  mirroring.value = null
}

async function remove(deleteRemote) {
  busy.value = true
  await props.run('remove_folder', { id: removing.value.id, deleteRemote })
  busy.value = false
  removing.value = null
}

function describe(folder) {
  if (!folder.exists) return 'Not found on this computer'
  if (!folder.enabled) return 'Off'
  if (folder.state === 'syncing') return 'Syncing...'
  if (folder.state === 'pending') return 'Waiting'
  if (folder.state === 'error') return folder.error
  return folder.last_sync ? `Synced ${ago(folder.last_sync, props.now)}` : 'Not synced yet'
}
</script>

<template>
  <div class="flex flex-1 flex-col gap-3">
    <button class="border-outline-variant flex shrink-0 items-center gap-3 rounded-2xl border p-4 text-left" :disabled="opening" @click="editIgnore">
      <span class="bg-secondary-container text-on-secondary-container flex size-9 shrink-0 items-center justify-center rounded-full">
        <Icon name="block" />
      </span>
      <span class="min-w-0 flex-1">
        <span class="block truncate font-medium">Skip files and folders</span>
        <span class="hint block truncate">{{ opening ? 'Opening...' : 'Opens in your text editor. Saving uploads it to Google Drive' }}</span>
      </span>
      <Icon name="open_in_new" class="text-on-surface-variant" />
    </button>

    <header class="flex items-center justify-between gap-3">
      <p class="hint min-w-0 truncate select-text">Saved to: <strong class="text-on-surface font-bold">My Drive/DriveBridge/{{ host }}</strong></p>
      <button class="button-filled" @click="run('add_folder')"><Icon name="add" />Add folder</button>
    </header>

    <TransitionGroup name="list" tag="div" class="relative flex flex-col gap-2">
      <section v-for="folder in folders" :key="folder.id" class="bg-surface-container overflow-hidden rounded-2xl">
        <div class="hover:bg-surface-high flex items-center gap-3 pr-4 transition-colors">
          <button data-plain class="flex min-w-0 flex-1 items-center gap-3 py-3 pl-4 text-left" :aria-expanded="open === folder.id" @click="open = open === folder.id ? null : folder.id">
            <span class="bg-secondary-container text-on-secondary-container flex size-9 shrink-0 items-center justify-center rounded-full">
              <Icon v-if="folder.state === 'syncing'" name="sync" class="animate-spin [animation-direction:reverse] [animation-duration:2s]" />
              <Icon v-else :name="icons[folder.name] ?? 'folder'" />
            </span>
            <span class="min-w-0 flex-1">
              <span class="block truncate font-medium">{{ folder.name }}</span>
              <span class="block truncate text-xs" :class="folder.state === 'error' ? 'text-error' : 'text-on-surface-variant'">
                {{ describe(folder) }}
              </span>
            </span>
            <Icon name="keyboard_arrow_down" class="text-on-surface-variant ease-emphasized transition-transform duration-300" :class="{ 'rotate-180': open === folder.id }" />
          </button>
          <Switch :checked="folder.enabled && folder.exists" :disabled="!folder.exists" :label="`Sync ${folder.name}`" @toggle="update(folder, { enabled: $event })" />
        </div>

        <Collapse :open="open === folder.id">
          <div class="border-outline-variant divide-outline-variant mr-4 ml-16 divide-y border-t">
            <div class="flex items-center gap-3 py-3">
              <div class="min-w-0 flex-1">
                <p class="break-all select-text">{{ folder.path }}</p>
                <p class="hint">{{ files(folder.stats.files) }}, {{ size(folder.stats.bytes) }}</p>
                <p v-if="folder.error" class="text-error text-xs break-words select-text">{{ folder.error }}</p>
              </div>
              <button class="button-text shrink-0" @click="removing = folder"><Icon name="delete" />Remove</button>
            </div>
            <div class="flex items-center gap-3 py-3">
              <div class="min-w-0 flex-1">
                <p>Deletions</p>
                <p class="hint">
                  {{ folder.mirror ? 'Files deleted here are moved to the Drive trash.' : 'Nothing is ever deleted on Drive.' }}
                </p>
              </div>
              <div class="border-outline relative grid w-56 shrink-0 grid-cols-2 rounded-full border p-0.5" role="group" :aria-label="`Mode for ${folder.name}`">
                <span
                  class="bg-secondary-container ease-emphasized absolute inset-y-0.5 left-0.5 w-[calc(50%-0.125rem)] rounded-full transition-transform duration-300"
                  :class="{ 'translate-x-full': folder.mirror }"
                  aria-hidden="true"
                />
                <button
                  v-for="mirror in [false, true]"
                  :key="String(mirror)"
                  class="flex h-8 items-center justify-center gap-2 rounded-full font-medium"
                  :class="folder.mirror === mirror ? 'text-on-secondary-container' : ''"
                  :aria-pressed="folder.mirror === mirror"
                  @click="choose(folder, mirror)"
                >
                  <Icon v-if="folder.mirror === mirror" name="check" class="size-[18px]" />
                  {{ mirror ? 'Mirror' : 'Backup' }}
                </button>
              </div>
            </div>
          </div>
        </Collapse>
      </section>
    </TransitionGroup>

    <div v-if="!folders.length" class="flex flex-1 flex-col items-center justify-center gap-3 text-center">
      <span class="bg-secondary-container text-on-secondary-container flex size-16 items-center justify-center rounded-full">
        <Icon name="folder" class="size-8" />
      </span>
      <p class="text-base font-medium">No folders yet</p>
      <p class="hint">Folders you add here are backed up to Google Drive.</p>
    </div>

    <Dialog v-if="mirroring" title="Turn on Mirror?" @close="mirroring = null">
      Files in the Drive copy of {{ mirroring.name }} that are not on this computer will be moved to the trash.
      <template #actions>
        <button class="button-text" @click="confirmMirror">Turn on</button>
        <button class="button-text" @click="mirroring = null">Cancel</button>
      </template>
    </Dialog>

    <Dialog v-if="removing" :title="`Remove ${removing.name}?`" @close="busy || (removing = null)">
      The files on this computer stay where they are. Do you also want to delete the copy in My Drive/DriveBridge/{{ host }}/{{
        removing.name
      }} on Google Drive?
      <template #actions>
        <button class="button-text" :disabled="busy" @click="remove(false)">Keep the Drive copy</button>
        <button class="button-text text-error" :disabled="busy" @click="remove(true)">Delete it from Drive too</button>
        <button class="button-text" :disabled="busy" @click="removing = null">Cancel</button>
      </template>
    </Dialog>
  </div>
</template>
