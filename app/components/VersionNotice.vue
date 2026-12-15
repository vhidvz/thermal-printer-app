<template>
  <div
    v-if="note"
    class="mb-6 rounded-xl border border-brass-500/25 bg-brass-500/6 px-4 py-3 text-xs leading-relaxed text-paper-dim"
    role="status"
  >
    <div class="flex flex-wrap items-center justify-between gap-3">
      <span class="font-medium text-brass-300">
        Your settings were brought up to date.
      </span>
      <button type="button" class="btn-ghost shrink-0 text-xs" @click="ack">{{ t('confirm') }}</button>
    </div>
    <p v-for="line in lines" :key="line" class="mt-2">{{ line }}</p>
    <p class="mt-2 font-mono text-[0.6875rem] ltr">
      schema {{ note.from }} → {{ note.to }} · {{ note.path }}
    </p>
  </div>
</template>

<script setup lang="ts">
import { inTauri, invoke } from '~/composables/useApi'
import { noticeLines, type MigrationNote } from '~/utils/migration'

const { t } = useT()
const note = ref<MigrationNote | null>(null)
const lines = computed(() => (note.value ? noticeLines(note.value) : []))

onMounted(async () => {
  if (!inTauri()) return
  try {
    note.value = await invoke<MigrationNote | null>('console_migration')
  } catch {
    note.value = null
  }
})

async function ack() {
  try {
    await invoke('console_migration_ack')
  } finally {
    note.value = null
  }
}
</script>
