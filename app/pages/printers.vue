<script setup lang="ts">
import type { PrinterInfo, Settings, TransportKind } from '~/composables/useApi'
const { t, num } = useT()
const api = useApi()
const settings = ref<Settings | null>(null)
const found = ref<PrinterInfo[]>([])
const searching = ref(false)
const saved = ref('')
const manual = reactive<{ kind: TransportKind; name: string }>({ kind: 'network', name: '' })
const kinds: TransportKind[] = ['windows-spooler', 'cups-raw', 'device', 'network', 'sandbox']

async function search() {
  searching.value = true
  found.value = await api.printers().catch(() => [])
  searching.value = false
}

async function save(next: Settings) {
  saved.value = ''
  try {
    settings.value = await api.saveSettings(next)
    saved.value = t('saved')
  } catch (e) {
    saved.value = (e as Error).message
  }
}

function use(kind: TransportKind, name: string) {
  if (!settings.value) return
  const width = settings.value.printer?.width_dots ?? 576
  save({ ...settings.value, printer: { kind, name, width_dots: width } })
}

const loadError = ref('')

onMounted(async () => {
  settings.value = await api.settings().catch((e: Error) => {
    loadError.value = e.message
    return null
  })
  await search()
})
</script>

<template>
  <p v-if="loadError" class="panel max-w-3xl border-crimson text-crimson" role="alert">{{ t('problem') }}: {{ loadError }}</p>
  <section v-if="settings" class="max-w-3xl">
    <h1 class="mb-6 text-2xl font-bold">{{ t('printers') }}</h1>

    <div class="panel mb-6">
      <div class="mb-4 flex items-center justify-between">
        <h2 class="font-semibold">{{ t('find') }}</h2>
        <button class="btn" :disabled="searching" @click="search">{{ t('find') }}</button>
      </div>
      <p v-if="!found.length && !searching" class="text-sm text-graphite">{{ t('noneFound') }}</p>
      <ul class="divide-y divide-rule">
        <li v-for="p in found" :key="p.kind + p.name" class="flex items-center justify-between gap-4 py-3">
          <div>
            <p class="font-medium" dir="auto">{{ p.name }}</p>
            <p class="text-xs text-graphite">{{ t(p.kind) }}<span v-if="p.is_default"> · {{ t('default') }}</span></p>
          </div>
          <span v-if="settings.printer?.kind === p.kind && settings.printer?.name === p.name" class="text-sm text-ok">✓ {{ t('printer') }}</span>
          <button v-else class="btn btn-primary" @click="use(p.kind, p.name)">{{ t('use') }}</button>
        </li>
      </ul>
    </div>

    <form class="panel mb-6 grid gap-4 sm:grid-cols-[1fr_2fr_auto] sm:items-end" @submit.prevent="use(manual.kind, manual.name)">
      <h2 class="font-semibold sm:col-span-3">{{ t('manual') }}</h2>
      <label>
        <span class="label">{{ t('kind') }}</span>
        <select v-model="manual.kind" class="field">
          <option v-for="k in kinds" :key="k" :value="k">{{ t(k) }}</option>
        </select>
      </label>
      <label>
        <span class="label">{{ t('name') }}</span>
        <input v-model.trim="manual.name" class="field" dir="ltr" :placeholder="manual.kind === 'network' ? '192.168.1.50:9100' : manual.kind === 'device' ? '/dev/usb/lp0' : ''" />
      </label>
      <button class="btn btn-primary" type="submit" :disabled="manual.kind !== 'sandbox' && !manual.name">{{ t('use') }}</button>
    </form>

    <form v-if="settings.printer" class="panel grid gap-4 sm:grid-cols-2" @submit.prevent="save(settings)">
      <label>
        <span class="label">{{ t('width') }}</span>
        <select v-model.number="settings.printer.width_dots" class="field">
          <option :value="384">{{ t('mm58') }}</option>
          <option :value="576">{{ t('mm80') }}</option>
        </select>
      </label>
      <label>
        <span class="label">{{ t('mode') }}</span>
        <select v-model="settings.mode" class="field">
          <option value="text">{{ t('modeText') }}</option>
          <option value="photo">{{ t('modePhoto') }}</option>
        </select>
      </label>
      <label>
        <span class="label">{{ t('threshold') }} ({{ num(settings.threshold) }})</span>
        <input v-model.number="settings.threshold" type="range" min="60" max="230" class="w-full" />
      </label>
      <label>
        <span class="label">{{ t('cut') }}</span>
        <select v-model="settings.cut" class="field">
          <option value="partial">{{ t('cutPartial') }}</option>
          <option value="full">{{ t('cutFull') }}</option>
          <option value="none">{{ t('cutNone') }}</option>
        </select>
      </label>
      <label>
        <span class="label">{{ t('feed') }}</span>
        <input v-model.number="settings.feed_lines" type="number" min="0" max="20" class="field" />
      </label>
      <div class="flex items-end gap-3">
        <button class="btn btn-primary" type="submit">{{ t('save') }}</button>
        <span class="text-sm" role="status">{{ saved }}</span>
      </div>
    </form>
  </section>
</template>
