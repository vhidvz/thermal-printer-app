<script setup lang="ts">
import type { Health, JobRecord, ApiError, NamedPrinter } from '~/composables/useApi'
const { t, when, num } = useT()
const api = useApi()
const health = ref<Health | null>(null)
const jobs = ref<JobRecord[]>([])
const busy = ref('')
// The last result per printer, so two printers' answers never overwrite each other.
const messages = reactive<Record<string, string>>({})

async function load() {
  health.value = await api.health().catch(() => null)
  jobs.value = await api.jobs(5).catch(() => [])
}

async function run(printer: string, fn: () => Promise<JobRecord>) {
  busy.value = printer
  messages[printer] = ''
  try {
    messages[printer] = t((await fn()).state)
  } catch (e) {
    messages[printer] = (e as ApiError).record?.error ?? (e as Error).message
  } finally {
    busy.value = ''
    await load()
  }
}

const printSample = (p: NamedPrinter) =>
  run(p.id, async () => api.print(await renderSample(p.width_dots), { printer: p.id, job_id: `sample-${p.id}-${Date.now()}` }))

const width = (dots: number) => (dots === 384 ? t('mm58') : dots === 576 ? t('mm80') : num(dots))

// A job names the connection it went to; show the printer's own label for it when one matches.
const printerOf = (job: JobRecord) => {
  const p = health.value?.printers.find((x) => x.kind === job.kind && x.name === job.printer)
  return p ? p.label || p.id : job.printer || t('sandbox')
}

onMounted(load)
</script>

<template>
  <section class="max-w-3xl">
    <h1 class="mb-6 text-2xl font-bold">{{ t('overview') }}</h1>

    <div v-if="!health?.printers?.length" class="panel mb-6">
      <p class="mb-4 font-semibold">{{ t('notReady') }}</p>
      <NuxtLink to="/printers" class="btn btn-primary">{{ t('chooseOne') }}</NuxtLink>
    </div>

    <div v-for="p in health?.printers ?? []" :key="p.id" class="panel mb-4">
      <div class="flex items-start justify-between gap-4">
        <div>
          <p class="text-xl font-semibold" dir="auto">{{ p.label || p.name || t('sandbox') }}</p>
          <p class="text-sm text-graphite">
            <span dir="ltr">{{ p.id }}</span> · {{ t(p.kind) }} · {{ width(p.width_dots) }}
          </p>
        </div>
        <span v-if="health?.default_printer === p.id" class="text-sm text-ok">✓ {{ t('isDefault') }}</span>
      </div>
      <div class="mt-4 flex flex-wrap gap-3">
        <button class="btn btn-primary" :disabled="busy === p.id" @click="run(p.id, () => api.testPage(p.id))">{{ t('testPage') }}</button>
        <button class="btn" :disabled="busy === p.id" @click="printSample(p)">{{ t('persianSample') }}</button>
      </div>
      <p v-if="messages[p.id]" class="mt-3 text-sm" role="status">{{ messages[p.id] }}</p>
    </div>

    <h2 class="mb-3 mt-8 font-semibold">{{ t('lastJobs') }}</h2>
    <p v-if="!jobs.length" class="text-sm text-graphite">{{ t('noJobs') }}</p>
    <ul v-else class="panel divide-y divide-rule p-0!">
      <li v-for="job in jobs" :key="job.id" class="flex items-center justify-between gap-4 px-5 py-3 text-sm">
        <JobBadge :state="job.state" />
        <span class="text-graphite" dir="auto">{{ printerOf(job) }}</span>
        <span class="text-graphite">{{ when(job.at) }}</span>
      </li>
    </ul>
  </section>
</template>
