<script setup lang="ts">
import type { Settings } from '~/composables/useApi'
const { t, setLang } = useT()
const api = useApi()
const settings = ref<Settings | null>(null)
const origins = ref('')
const saved = ref('')

const loadError = ref('')

onMounted(async () => {
  settings.value = await api.settings().catch((e: Error) => {
    loadError.value = e.message
    return null
  })
  origins.value = settings.value?.allowed_origins.join('\n') ?? ''
})

async function save() {
  if (!settings.value) return
  saved.value = ''
  const next = {
    ...settings.value,
    allowed_origins: origins.value.split('\n').map((o) => o.trim()).filter(Boolean),
  }
  try {
    // Login start is the operating system's; the setting records what was asked.
    if ('__TAURI_INTERNALS__' in window) {
      const autostart = await import('@tauri-apps/plugin-autostart')
      if (next.autostart) await autostart.enable()
      else await autostart.disable()
    }
    settings.value = await api.saveSettings(next)
    setLang(settings.value.language)
    saved.value = t('saved')
  } catch (e) {
    saved.value = (e as Error).message
  }
}
</script>

<template>
  <p v-if="loadError" class="panel max-w-2xl border-crimson text-crimson" role="alert">{{ t('problem') }}: {{ loadError }}</p>
  <form v-if="settings" class="max-w-2xl" @submit.prevent="save">
    <h1 class="mb-6 text-2xl font-bold">{{ t('settings') }}</h1>
    <div class="panel grid gap-5">
      <label>
        <span class="label">{{ t('origins') }}</span>
        <textarea v-model="origins" rows="4" class="field font-mono" dir="ltr" />
        <span class="mt-1 block text-xs text-graphite">{{ t('originsHelp') }}</span>
      </label>
      <label>
        <span class="label">{{ t('port') }}</span>
        <input v-model.number="settings.port" type="number" min="1024" max="65535" class="field" dir="ltr" />
        <span class="mt-1 block text-xs text-graphite">{{ t('portHelp') }}</span>
      </label>
      <label class="flex items-center gap-3">
        <input v-model="settings.autostart" type="checkbox" class="h-5 w-5" />
        <span>{{ t('autostart') }}</span>
      </label>
      <label>
        <span class="label">{{ t('language') }}</span>
        <select v-model="settings.language" class="field">
          <option value="fa">فارسی</option>
          <option value="en">English</option>
        </select>
      </label>
      <div class="flex items-center gap-3">
        <button class="btn btn-primary" type="submit">{{ t('save') }}</button>
        <span class="text-sm" role="status">{{ saved }}</span>
      </div>
    </div>
  </form>
</template>
