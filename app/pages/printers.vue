<script setup lang="ts">
import type { NamedPrinter, PrinterInfo, Settings, TransportKind } from '~/composables/useApi'
const { t, num } = useT()
const api = useApi()
const settings = ref<Settings | null>(null)
const found = ref<PrinterInfo[]>([])
const searching = ref(false)
const saved = ref('')
const loadError = ref('')
const manual = reactive<{ kind: TransportKind; name: string }>({ kind: 'network', name: '' })
const kinds: TransportKind[] = ['windows-spooler', 'cups-raw', 'device', 'network', 'sandbox']

async function search() {
  searching.value = true
  found.value = await api.printers().catch(() => [])
  searching.value = false
}

async function save() {
  if (!settings.value) return
  saved.value = ''
  try {
    settings.value = await api.saveSettings(settings.value)
    saved.value = t('saved')
  } catch (e) {
    saved.value = (e as Error).message
  }
}

// A fresh name a caller can ask for: printer-1, printer-2, … whichever is free.
function freeId(): string {
  const taken = new Set(settings.value?.printers.map((p) => p.id))
  let n = 1
  while (taken.has(`printer-${n}`)) n++
  return `printer-${n}`
}

function add(kind: TransportKind, name: string) {
  if (!settings.value) return
  const printer: NamedPrinter = { id: freeId(), label: name, kind, name, width_dots: 576 }
  settings.value.printers.push(printer)
  settings.value.default_printer ??= printer.id
  save()
}

// Renaming carries the default with it, so the saved default always names a printer that exists.
function rename(printer: NamedPrinter, next: string) {
  if (!settings.value) return
  const id = next.trim()
  if (settings.value.default_printer === printer.id) settings.value.default_printer = id
  printer.id = id
}

function remove(id: string) {
  if (!settings.value) return
  settings.value.printers = settings.value.printers.filter((p) => p.id !== id)
  if (settings.value.default_printer === id) settings.value.default_printer = settings.value.printers[0]?.id ?? null
  save()
}

const inUse = (p: PrinterInfo) => settings.value?.printers.some((x) => x.kind === p.kind && x.name === p.name)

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
    <h1 class="mb-2 text-2xl font-bold">{{ t('printers') }}</h1>
    <p class="mb-6 text-sm text-graphite">{{ t('twoAtOnce') }}</p>

    <form class="panel mb-6" @submit.prevent="save">
      <h2 class="mb-4 font-semibold">{{ t('inUse') }}</h2>
      <p v-if="!settings.printers.length" class="text-sm text-graphite">{{ t('notReady') }}</p>
      <!-- Keyed by position: the name is being edited, and a key that changes on each keystroke drops the focus. -->
      <div v-for="(p, i) in settings.printers" :key="i" class="mb-4 grid gap-3 border-b border-rule pb-4 last:border-0 sm:grid-cols-2">
        <label>
          <span class="label">{{ t('printerLabel') }}</span>
          <input v-model.trim="p.label" class="field" dir="auto" />
        </label>
        <label>
          <span class="label">{{ t('printerId') }}</span>
          <input :value="p.id" class="field" dir="ltr" pattern="[a-z0-9-]{1,32}" @change="rename(p, ($event.target as HTMLInputElement).value)" />
        </label>
        <label>
          <span class="label">{{ t('width') }}</span>
          <select v-model.number="p.width_dots" class="field">
            <option :value="384">{{ t('mm58') }}</option>
            <option :value="576">{{ t('mm80') }}</option>
          </select>
        </label>
        <div class="flex items-end justify-between gap-3">
          <p class="text-xs text-graphite" dir="auto">{{ t(p.kind) }} · <span dir="ltr">{{ p.name || '—' }}</span></p>
          <div class="flex gap-2">
            <span v-if="settings.default_printer === p.id" class="self-center text-sm text-ok">✓ {{ t('isDefault') }}</span>
            <button v-else type="button" class="btn" @click="settings.default_printer = p.id">{{ t('makeDefault') }}</button>
            <button type="button" class="btn" @click="remove(p.id)">{{ t('remove') }}</button>
          </div>
        </div>
      </div>
      <div v-if="settings.printers.length" class="flex items-center gap-3">
        <button class="btn btn-primary" type="submit">{{ t('save') }}</button>
        <span class="text-sm" role="status">{{ saved }}</span>
      </div>
    </form>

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
          <span v-if="inUse(p)" class="text-sm text-ok">✓ {{ t('inUse') }}</span>
          <button v-else class="btn btn-primary" @click="add(p.kind, p.name)">{{ t('add') }}</button>
        </li>
      </ul>
    </div>

    <form class="panel mb-6 grid gap-4 sm:grid-cols-[1fr_2fr_auto] sm:items-end" @submit.prevent="add(manual.kind, manual.name)">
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
      <button class="btn btn-primary" type="submit" :disabled="manual.kind !== 'sandbox' && !manual.name">{{ t('add') }}</button>
    </form>

    <form class="panel grid gap-4 sm:grid-cols-2" @submit.prevent="save">
      <h2 class="font-semibold sm:col-span-2">{{ t('shared') }}</h2>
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
