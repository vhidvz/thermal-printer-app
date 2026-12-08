<template>
  <div>
    <PageHeader :kicker="t('printers')" :title="t('printers')" :lede="t('printersLede')">
      <template #actions>
        <button type="button" class="btn-ghost" :disabled="searching" @click="search">
          {{ searching ? t('loading') : t('find') }}
        </button>
        <button type="button" class="btn-primary" :disabled="!form" @click="save">
          {{ t('save') }}
        </button>
      </template>
    </PageHeader>

    <div v-if="!form" class="glass p-6 text-sm text-paper-mute">{{ t('loading') }}</div>

    <template v-else>
      <!-- in use -->
      <GlassCard class="mb-6">
        <SectionHead :title="t('inUse')" :note="`${form.printers.length}`" />
        <p v-if="!form.printers.length" class="text-sm text-paper-mute">{{ t('emptyPrinters') }}</p>
        <div v-for="(printer, index) in form.printers" :key="index" class="border-b hairline py-4 last:border-0">
          <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
            <label class="block">
              <span class="data-label mb-1 block">{{ t('label') }}</span>
              <input v-model.trim="printer.label" class="field" dir="auto" />
            </label>
            <label class="block">
              <span class="data-label mb-1 block">{{ t('printerName') }}</span>
              <input v-model.trim="printer.id" class="field ltr" dir="ltr" />
            </label>
            <label class="block">
              <span class="data-label mb-1 block">{{ t('width') }}</span>
              <input v-model.number="printer.width_dots" type="number" min="8" max="2048" class="field ltr" dir="ltr" />
            </label>
            <div class="flex items-end gap-2">
              <StatusPill v-if="stateOf(printer.id)" :tone="toneOf(stateOf(printer.id)!)" :label="t(stateOf(printer.id)!)" />
              <span v-if="form.default_printer === printer.id" class="text-xs text-ok">{{ t('default') }}</span>
              <button v-else type="button" class="btn-ghost text-xs" @click="form.default_printer = printer.id">
                {{ t('makeDefault') }}
              </button>
              <button type="button" class="btn-danger ms-auto text-xs" @click="remove(printer.id)">
                {{ t('remove') }}
              </button>
            </div>
          </div>

          <p class="mt-3 text-[0.6875rem] text-paper-mute">
            {{ t(printer.kind) }} · <span class="font-mono ltr">{{ printer.name || '—' }}</span>
          </p>

          <div v-if="printer.kind === 'serial'" class="mt-3 grid gap-3 sm:grid-cols-2">
            <label class="block">
              <span class="data-label mb-1 block">{{ t('baud') }}</span>
              <select v-model.number="printer.baud" class="field">
                <option v-for="speed in BAUDS" :key="speed" :value="speed">{{ speed }}</option>
              </select>
            </label>
            <label class="block">
              <span class="data-label mb-1 block">{{ t('flow') }}</span>
              <select v-model="printer.flow" class="field">
                <option value="none">{{ t('flowNone') }}</option>
                <option value="xon-xoff">{{ t('flowXon') }}</option>
                <option value="rts-cts">{{ t('flowRts') }}</option>
              </select>
            </label>
          </div>
        </div>
      </GlassCard>

      <!-- found -->
      <GlassCard class="mb-6">
        <SectionHead :title="t('found')" :note="searching ? t('loading') : `${found.length}`" />
        <p v-if="!found.length && !searching" class="text-sm text-paper-mute">{{ t('noneFound') }}</p>
        <ul v-else class="divide-y divide-white/5">
          <li v-for="printer in found" :key="`${printer.kind}-${printer.name}`" class="flex items-center justify-between gap-3 py-3">
            <div class="min-w-0">
              <p class="truncate text-sm text-paper" dir="auto">{{ printer.name }}</p>
              <p class="text-xs text-paper-mute">
                {{ t(printer.kind) }}<span v-if="printer.is_default"> · {{ t('default') }}</span>
              </p>
            </div>
            <span v-if="inUse(printer)" class="shrink-0 text-xs text-ok">{{ t('inUse') }}</span>
            <button v-else type="button" class="btn-ghost shrink-0 text-xs" @click="add(printer.kind, printer.name)">
              {{ t('add') }}
            </button>
          </li>
        </ul>
      </GlassCard>

      <!-- manual -->
      <GlassCard class="mb-6">
        <SectionHead :title="t('manual')" />
        <form class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4" @submit.prevent="addManual">
          <label class="block">
            <span class="data-label mb-1 block">{{ t('kind') }}</span>
            <select v-model="manual.kind" class="field">
              <option v-for="kind in KINDS" :key="kind" :value="kind">{{ t(kind) }}</option>
            </select>
          </label>
          <label class="block lg:col-span-2">
            <span class="data-label mb-1 block">{{ t('name') }}</span>
            <input
              v-model.trim="manual.name"
              class="field ltr"
              dir="ltr"
              :placeholder="manual.kind === 'network' ? '192.168.1.50:9100' : manual.kind === 'serial' ? '/dev/ttyUSB0' : ''"
            />
          </label>
          <div class="flex items-end">
            <button type="submit" class="btn-primary w-full" :disabled="manual.kind !== 'sandbox' && !manual.name">
              {{ t('add') }}
            </button>
          </div>
        </form>
        <div v-if="manual.kind === 'serial'" class="mt-3 grid gap-3 sm:grid-cols-2">
          <label class="block">
            <span class="data-label mb-1 block">{{ t('baud') }}</span>
            <select v-model.number="manual.baud" class="field">
              <option v-for="speed in BAUDS" :key="speed" :value="speed">{{ speed }}</option>
            </select>
          </label>
          <label class="block">
            <span class="data-label mb-1 block">{{ t('flow') }}</span>
            <select v-model="manual.flow" class="field">
              <option value="none">{{ t('flowNone') }}</option>
              <option value="xon-xoff">{{ t('flowXon') }}</option>
              <option value="rts-cts">{{ t('flowRts') }}</option>
            </select>
          </label>
        </div>
        <p v-if="checkMessage" class="mt-3 text-xs text-paper-mute" role="status">{{ checkMessage }}</p>
      </GlassCard>

      <!-- shared -->
      <GlassCard>
        <SectionHead :title="t('shared')" />
        <div class="grid gap-4 sm:grid-cols-2">
          <label class="block">
            <span class="data-label mb-1 block">{{ t('mode') }}</span>
            <select v-model="form.mode" class="field">
              <option value="text">{{ t('modeText') }}</option>
              <option value="photo">{{ t('modePhoto') }}</option>
            </select>
          </label>
          <label class="block">
            <span class="data-label mb-1 block">{{ t('threshold') }} ({{ form.threshold }})</span>
            <input v-model.number="form.threshold" type="range" min="60" max="230" class="w-full" />
          </label>
          <label class="block">
            <span class="data-label mb-1 block">{{ t('cut') }}</span>
            <select v-model="form.cut" class="field">
              <option value="partial">{{ t('cutPartial') }}</option>
              <option value="full">{{ t('cutFull') }}</option>
              <option value="none">{{ t('cutNone') }}</option>
            </select>
          </label>
          <label class="block">
            <span class="data-label mb-1 block">{{ t('feed') }}</span>
            <input v-model.number="form.feed_lines" type="number" min="0" max="20" class="field ltr" dir="ltr" />
          </label>
        </div>
      </GlassCard>
    </template>
  </div>
</template>

<script setup lang="ts">
import type { NamedPrinter, PrinterInfo, PrinterStatus, SettingsInput, TransportKind } from '~/composables/useApi'

const { t } = useT()
const api = useApi()
const store = useSettings()
const health = useState<{ printers: { id: string; status: PrinterStatus }[] } | null>('health', () => null)

const BAUDS = [9600, 19200, 38400, 57600, 115200]
const KINDS: TransportKind[] = ['windows-spooler', 'cups-raw', 'device', 'serial', 'network', 'sandbox']

const form = ref<SettingsInput | null>(null)
const found = ref<PrinterInfo[]>([])
const searching = ref(false)
const checkMessage = ref('')
const readings = ref<Record<string, PrinterStatus>>({})
const manual = reactive({
  kind: 'network' as TransportKind,
  name: '',
  baud: 9600,
  flow: 'xon-xoff' as 'none' | 'xon-xoff' | 'rts-cts',
})

onMounted(async () => {
  await store.refresh()
  form.value = store.input()
  await search()
  await loadStatuses()
  statusTimer = setInterval(loadStatuses, 30_000)
})

onBeforeUnmount(() => clearInterval(statusTimer))

let statusTimer: ReturnType<typeof setInterval> | undefined

async function loadStatuses() {
  try {
    const list = await api.printerStatus()
    for (const reading of list) readings.value[reading.id] = reading.status
  } catch {
    /* the health cache still has the last value */
  }
}

function freeId(): string {
  const taken = new Set(form.value?.printers.map((printer) => printer.id))
  let n = 1
  while (taken.has(`printer-${n}`)) n += 1
  return `printer-${n}`
}

function inUse(printer: PrinterInfo) {
  return form.value?.printers.some((item) => item.kind === printer.kind && item.name === printer.name)
}

function add(kind: TransportKind, name: string) {
  if (!form.value) return
  const printer: NamedPrinter = {
    id: freeId(),
    label: name,
    kind,
    name,
    width_dots: 576,
    baud: kind === 'serial' ? 9600 : null,
    flow: 'xon-xoff',
  }
  form.value.printers.push(printer)
  form.value.default_printer ??= printer.id
}

async function addManual() {
  if (!form.value) return
  checkMessage.value = ''
  if (manual.kind === 'network') {
    try {
      const result = await api.checkPrinter({ kind: 'network', name: manual.name })
      checkMessage.value = result.reachable
        ? t('reachable')
        : `${t('unreachable')}${result.detail ? `: ${result.detail}` : ''}`
      if (!result.reachable) return
    } catch (e) {
      checkMessage.value = e instanceof Error ? e.message : String(e)
      return
    }
  }
  add(manual.kind, manual.name)
  if (manual.kind === 'serial' && form.value) {
    const added = form.value.printers[form.value.printers.length - 1]
    added.baud = manual.baud
    added.flow = manual.flow
  }
  manual.name = ''
}

function remove(id: string) {
  if (!form.value) return
  form.value.printers = form.value.printers.filter((printer) => printer.id !== id)
  if (form.value.default_printer === id) form.value.default_printer = form.value.printers[0]?.id ?? null
}

async function search() {
  searching.value = true
  try {
    found.value = await api.printers()
  } catch {
    found.value = []
  } finally {
    searching.value = false
  }
}

async function save() {
  if (!form.value) return
  try {
    await store.save(form.value)
    form.value = store.input()
    await loadStatuses()
    toast('ok', t('saved'))
  } catch (e) {
    toast('error', e instanceof Error ? e.message : String(e))
  }
}

function stateOf(id: string): PrinterStatus | null {
  return readings.value[id] ?? health.value?.printers.find((printer) => printer.id === id)?.status ?? null
}

function toneOf(status: PrinterStatus) {
  return status === 'ready' ? 'ok' : status === 'unknown' ? 'muted' : 'danger'
}
</script>
