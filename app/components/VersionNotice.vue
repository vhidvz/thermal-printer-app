<template>
  <div
    v-if="note"
    class="mb-6 rounded-xl border border-brass-500/25 bg-brass-500/6 px-4 py-3 text-xs leading-relaxed text-paper-dim"
    role="status"
  >
    <div class="flex flex-wrap items-center justify-between gap-3">
      <span class="font-medium text-brass-300">
        {{ lang === 'fa' ? 'تنظیمات از نسخهٔ پیشین به‌روز شد.' : 'Your settings were brought up to date.' }}
      </span>
      <button type="button" class="btn-ghost shrink-0 text-xs" @click="ack">{{ t('confirm') }}</button>
    </div>
    <p class="mt-2 font-mono text-[0.6875rem] ltr">
      schema {{ note.from }} → {{ note.to }} · {{ note.path }}
    </p>
  </div>
</template>

<script setup lang="ts">
import { inTauri, invoke } from '~/composables/useApi'

interface MigrationNote {
  from: number
  to: number
  path: string
  backup: string | null
}

const { t, lang } = useT()
const note = ref<MigrationNote | null>(null)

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
