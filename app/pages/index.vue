<script setup lang="ts">
import type { Health, JobRecord, ApiError } from '~/composables/useApi'
const { t, when, num } = useT()
const api = useApi()
const health = ref<Health | null>(null)
const jobs = ref<JobRecord[]>([])
const busy = ref(false)
const message = ref('')

async function load() {
  health.value = await api.health().catch(() => null)
  jobs.value = await api.jobs(5).catch(() => [])
}

async function run(fn: () => Promise<JobRecord>) {
  busy.value = true
  message.value = ''
  try {
    const record = await fn()
    message.value = t(record.state)
  } catch (e) {
    message.value = (e as ApiError).record?.error ?? (e as Error).message
  } finally {
    busy.value = false
    await load()
  }
}

const printSample = () =>
  run(async () => api.print(await renderSample(health.value?.printer?.width_dots ?? 576), { job_id: `sample-${Date.now()}` }))

onMounted(load)
</script>

<template>
  <section class="max-w-3xl">
    <h1 class="mb-6 text-2xl font-bold">{{ t('overview') }}</h1>

    <div class="panel mb-6">
      <template v-if="health?.printer">
        <p class="text-sm text-graphite">{{ t('printer') }}</p>
        <p class="mb-1 text-xl font-semibold" dir="auto">{{ health.printer.name || t('sandbox') }}</p>
        <p class="text-sm text-graphite">
          {{ t(health.printer.kind) }} · {{ health.printer.width_dots === 384 ? t('mm58') : health.printer.width_dots === 576 ? t('mm80') : num(health.printer.width_dots) }}
        </p>
        <div class="mt-5 flex flex-wrap gap-3">
          <button class="btn btn-primary" :disabled="busy" @click="run(api.testPage)">{{ t('testPage') }}</button>
          <button class="btn" :disabled="busy" @click="printSample">{{ t('persianSample') }}</button>
        </div>
        <p v-if="message" class="mt-3 text-sm" role="status">{{ message }}</p>
      </template>
      <template v-else>
        <p class="mb-4 font-semibold">{{ t('notReady') }}</p>
        <NuxtLink to="/printers" class="btn btn-primary">{{ t('chooseOne') }}</NuxtLink>
      </template>
    </div>

    <h2 class="mb-3 font-semibold">{{ t('lastJobs') }}</h2>
    <p v-if="!jobs.length" class="text-sm text-graphite">{{ t('noJobs') }}</p>
    <ul v-else class="panel divide-y divide-rule p-0!">
      <li v-for="job in jobs" :key="job.id" class="flex items-center justify-between gap-4 px-5 py-3 text-sm">
        <JobBadge :state="job.state" />
        <span class="text-graphite">{{ when(job.at) }}</span>
      </li>
    </ul>
  </section>
</template>
