<template>
  <div>
    <PageHeader :kicker="t('overviewKicker')" :title="t('overviewTitle')" :lede="t('overviewLede')">
      <template #actions>
        <NuxtLink to="/guide" class="btn-ghost">{{ t('guide') }}</NuxtLink>
        <button type="button" class="btn-ghost" @click="openDocs">{{ t('apiDocs') }}</button>
      </template>
    </PageHeader>

    <!-- status band -->
    <div class="mb-6 grid gap-4 md:grid-cols-3">
      <GlassCard data-reveal class="hover-glow">
        <div class="mb-3 flex items-center justify-between">
          <span class="data-label">{{ t('apiCard') }}</span>
          <StatusPill :tone="shell.serverUp.value ? 'ok' : 'danger'" :label="shell.serverUp.value ? t('serving') : t('apiOffline')" />
        </div>
        <button
          type="button"
          class="max-w-full cursor-pointer truncate text-start font-mono text-sm text-paper tabular ltr hover:text-brass-300"
          :title="t('copy')"
          @click="copyText(shell.apiBase.value)"
        >
          {{ shell.apiBase.value }}
        </button>
        <p class="mt-1 text-xs text-paper-mute">{{ health?.printers.length ?? 0 }} {{ t('printers').toLowerCase() }}</p>
      </GlassCard>

      <GlassCard data-reveal class="hover-glow">
        <div class="mb-3 flex items-center justify-between">
          <span class="data-label">{{ t('defaultPrinterCard') }}</span>
          <StatusPill
            v-if="defaultPrinter"
            :tone="statusTone(statusOf(defaultPrinter))"
            :label="t(statusOf(defaultPrinter))"
          />
        </div>
        <div class="text-base text-paper">{{ defaultPrinter?.label || defaultPrinter?.id || t('noPrinterYet') }}</div>
        <div class="mt-1 text-xs text-paper-mute">
          {{ defaultPrinter ? t(defaultPrinter.kind) : ' ' }}
        </div>
        <NuxtLink to="/printers" class="mt-2 inline-block text-xs text-brass-400 hover:text-brass-300">
          {{ defaultPrinter ? t('printers') : t('choosePrinter') }} →
        </NuxtLink>
      </GlassCard>

      <GlassCard data-reveal class="hover-glow">
        <div class="mb-3 flex items-center justify-between">
          <span class="data-label">{{ t('sessionCard') }}</span>
          <span class="font-mono text-[0.6875rem] text-paper-mute ltr">v{{ shell.version.value || '—' }}</span>
        </div>
        <div class="font-mono text-lg text-paper tabular">{{ uptime }}</div>
        <div class="mt-1 text-xs text-paper-mute">{{ t('lastChecked') }}: {{ lastChecked }}</div>
      </GlassCard>
    </div>

    <div class="mb-6 grid gap-6 lg:grid-cols-[1.1fr_1fr]" data-reveal>
      <GettingStarted :health="health" :jobs="jobs" :origins="origins" />

      <GlassCard>
        <SectionHead :title="t('recentJobs')" :note="`${jobs.length}`" />
        <ul v-if="jobs.length" class="divide-y divide-white/5">
          <li v-for="job in jobs.slice(0, 6)" :key="job.id" class="flex items-center gap-3 py-2.5">
            <JobBadge :state="job.state" />
            <div class="min-w-0 flex-1">
              <div class="truncate text-xs text-paper-dim" dir="auto">{{ job.printer }}</div>
              <div class="truncate text-[0.6875rem] text-paper-mute">{{ job.origin || t('localProgram') }}</div>
            </div>
            <div class="shrink-0 text-end text-[0.6875rem] text-paper-mute">{{ when(job.at) }}</div>
          </li>
        </ul>
        <EmptyState v-else :title="t('noJobs')" :hint="t('checklistPrint')" />
        <NuxtLink to="/jobs" class="mt-3 inline-block text-xs text-brass-400 hover:text-brass-300">
          {{ t('seeAll') }} →
        </NuxtLink>
      </GlassCard>
    </div>

    <div data-reveal>
      <SectionHead :title="t('printers')" :note="`${health?.printers.length ?? 0}`" />
      <div v-if="health?.printers.length" class="grid gap-4 md:grid-cols-2">
        <PrinterCard
          v-for="printer in health.printers"
          :key="printer.id"
          :printer="printer"
          :status="statusOf(printer)"
          :is-default="health.default_printer === printer.id"
          :busy="busy === printer.id"
          :message="messages[printer.id]"
          @test="runTest(printer)"
          @sample="runSample(printer)"
          @check="runCheck(printer)"
          @make-default="makeDefault(printer)"
          @remove="removePrinter(printer)"
          @edit="navigateTo('/printers')"
        />
      </div>
      <GlassCard v-else>
        <EmptyState :title="t('noPrinterYet')" :hint="t('printersLede')">
          <template #actions>
            <NuxtLink to="/printers" class="btn-primary">{{ t('chooseOne') }}</NuxtLink>
          </template>
        </EmptyState>
      </GlassCard>
    </div>
  </div>
</template>

<script setup lang="ts">
import type { Health, HealthPrinter, JobRecord, PrinterStatus } from '~/composables/useApi'
import { renderSample } from '~/utils/sample'

const { t, when } = useT()
const api = useApi()
const shell = useShell()
const settingsStore = useSettings()
const health = useState<Health | null>('health', () => null)
const jobs = ref<JobRecord[]>([])
const busy = ref('')
const messages = reactive<Record<string, string>>({})
const readings = ref<Record<string, PrinterStatus>>({})

function statusOf(printer: HealthPrinter): PrinterStatus {
  return readings.value[printer.id] ?? printer.status
}

async function loadStatuses() {
  try {
    const list = await api.printerStatus()
    for (const reading of list) readings.value[reading.id] = reading.status
  } catch {
    /* the health cache still has the last value */
  }
}

const defaultPrinter = computed(
  () => health.value?.printers.find((printer) => printer.id === health.value?.default_printer) ?? null,
)
const origins = computed(() => settingsStore.settings.value?.allowed_origins ?? [])

const uptime = computed(() => {
  const seconds = health.value?.uptime_secs ?? 0
  const hours = Math.floor(seconds / 3600)
  const minutes = Math.floor((seconds % 3600) / 60)
  return hours ? `${hours}h ${minutes}m` : `${minutes}m`
})

const lastChecked = computed(() => {
  const at = settingsStore.settings.value?.update.last_checked
  return at ? when(at) : t('neverChecked')
})

function statusTone(status: PrinterStatus) {
  return status === 'ready' ? 'ok' : status === 'unknown' ? 'muted' : 'danger'
}

async function load() {
  health.value = await api.health().catch(() => null)
  jobs.value = await api.jobs(20).catch(() => [])
}

async function runTest(printer: HealthPrinter) {
  busy.value = printer.id
  messages[printer.id] = ''
  try {
    await api.testPage(printer.id)
    messages[printer.id] = t('SENT')
    toast('ok', t('testPage'))
  } catch (e) {
    messages[printer.id] = e instanceof Error ? e.message : String(e)
    toast('error', messages[printer.id])
  } finally {
    busy.value = ''
    await load()
    await loadStatuses()
  }
}

async function runSample(printer: HealthPrinter) {
  busy.value = printer.id
  try {
    const image = await renderSample(printer.width_dots)
    await api.print(image, { printer: printer.id, job_id: `sample-${printer.id}-${Date.now()}` })
    toast('ok', t('sample'))
  } catch (e) {
    toast('error', e instanceof Error ? e.message : String(e))
  } finally {
    busy.value = ''
    await load()
    await loadStatuses()
  }
}

async function runCheck(printer: HealthPrinter) {
  busy.value = printer.id
  try {
    const result = await api.checkPrinter({ printer: printer.id })
    readings.value[printer.id] = result.status
    messages[printer.id] = result.reachable
      ? t('reachable')
      : `${t('unreachable')}${result.detail ? `: ${result.detail}` : ''}`
  } catch (e) {
    messages[printer.id] = e instanceof Error ? e.message : String(e)
  } finally {
    busy.value = ''
  }
}

async function makeDefault(printer: HealthPrinter) {
  const input = settingsStore.input()
  if (!input) return
  input.default_printer = printer.id
  await settingsStore.save(input)
  await load()
}

async function removePrinter(printer: HealthPrinter) {
  const input = settingsStore.input()
  if (!input) return
  input.printers = input.printers.filter((item) => item.id !== printer.id)
  if (input.default_printer === printer.id) input.default_printer = input.printers[0]?.id ?? null
  await settingsStore.save(input)
  await load()
}

async function openDocs() {
  await openExternal(`${shell.apiBase.value}/api/docs`)
}

let timer: ReturnType<typeof setInterval> | undefined
let statusTimer: ReturnType<typeof setInterval> | undefined
onMounted(async () => {
  await Promise.all([load(), settingsStore.refresh()])
  await loadStatuses()
  timer = setInterval(load, 6000)
  statusTimer = setInterval(loadStatuses, 30_000)
})
onBeforeUnmount(() => {
  clearInterval(timer)
  clearInterval(statusTimer)
})
</script>
