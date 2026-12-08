<template>
  <div class="glass p-5">
    <div class="mb-3 flex items-center justify-between gap-3">
      <span class="data-label">{{ t('updates') }}</span>
      <span class="font-mono text-xs text-paper-mute ltr">v{{ shell.version.value || '—' }}</span>
    </div>
    <p class="text-sm text-paper-dim">
      {{ t('lastChecked') }}:
      <span>{{ lastChecked }}</span>
    </p>
    <p v-if="updates.info.value" class="mt-2 text-sm text-brass-300">
      {{ t('updateAvailable') }} · {{ updates.info.value.version }}
    </p>
    <p v-if="updates.error.value" class="mt-2 text-xs text-danger" role="alert">{{ updates.error.value }}</p>
    <div class="mt-4 flex flex-wrap gap-2">
      <button type="button" class="btn-primary text-xs" :disabled="updates.checking.value" @click="updates.check(true)">
        {{ updates.checking.value ? t('loading') : t('checkNow') }}
      </button>
      <button
        v-if="updates.info.value"
        type="button"
        class="btn-ghost text-xs"
        :disabled="updates.busy.value"
        @click="updates.install()"
      >
        {{ t('installUpdate') }}
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { inTauri, invoke } from '~/composables/useApi'

const { t, when } = useT()
const shell = useShell()
const updates = useUpdates()
const settings = ref<{ update: { last_checked: string | null } } | null>(null)

const lastChecked = computed(() => {
  const at = settings.value?.update.last_checked
  return at ? when(at) : t('neverChecked')
})

onMounted(async () => {
  if (!inTauri()) return
  try {
    settings.value = await invoke('console_settings_get')
  } catch {
    settings.value = null
  }
})
</script>
