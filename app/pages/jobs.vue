<template>
  <div>
    <PageHeader :kicker="t('jobs')" :title="t('jobs')" :lede="t('jobsLede')">
      <template #actions>
        <button type="button" class="btn-danger" @click="clearHistory">{{ t('clearHistory') }}</button>
      </template>
    </PageHeader>

    <GlassCard class="mb-6">
      <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <label class="block">
          <span class="data-label mb-1 block">{{ t('filterState') }}</span>
          <select v-model="stateFilter" class="field">
            <option value="all">{{ t('all') }}</option>
            <option value="IN_FLIGHT">{{ t('IN_FLIGHT') }}</option>
            <option value="SPOOLED">{{ t('SPOOLED') }}</option>
            <option value="SENT">{{ t('SENT') }}</option>
            <option value="SANDBOXED">{{ t('SANDBOXED') }}</option>
            <option value="FAILED">{{ t('FAILED') }}</option>
          </select>
        </label>
        <label class="block">
          <span class="data-label mb-1 block">{{ t('filterPrinter') }}</span>
          <select v-model="printerFilter" class="field">
            <option value="all">{{ t('all') }}</option>
            <option v-for="name in printers" :key="name" :value="name">{{ name }}</option>
          </select>
        </label>
        <label class="block">
          <span class="data-label mb-1 block">{{ t('filterSite') }}</span>
          <select v-model="siteFilter" class="field">
            <option value="all">{{ t('all') }}</option>
            <option v-for="site in sites" :key="site" :value="site">{{ site }}</option>
          </select>
        </label>
        <label class="block">
          <span class="data-label mb-1 block">{{ t('search') }}</span>
          <input v-model.trim="search" class="field" :placeholder="t('searchHint')" />
        </label>
      </div>
    </GlassCard>

    <GlassCard :pad="false">
      <EmptyState v-if="!filtered.length" :title="t('noJobs')" :hint="t('jobsLede')" />
      <ul v-else class="divide-y divide-white/5">
        <li v-for="job in filtered" :key="job.id">
          <button
            type="button"
            class="flex w-full items-center gap-3 px-6 py-3 text-start transition-colors hover:bg-white/[0.02]"
            :aria-expanded="expanded === job.id"
            @click="expanded = expanded === job.id ? null : job.id"
          >
            <JobBadge :state="job.state" />
            <div class="min-w-0 flex-1">
              <div class="truncate text-sm text-paper" dir="auto">{{ job.printer }}</div>
              <div class="truncate text-[0.6875rem] text-paper-mute">
                {{ job.origin || t('localProgram') }}
                <span v-if="job.job_id" class="ms-2 font-mono ltr">{{ job.job_id }}</span>
              </div>
            </div>
            <div class="shrink-0 text-end text-[0.6875rem] text-paper-mute">
              <div>{{ when(job.at) }}</div>
              <div class="font-mono ltr">{{ num(job.bytes) }} {{ t('bytes') }}</div>
            </div>
          </button>

          <div v-if="expanded === job.id" class="px-6 pb-5">
            <p v-if="job.error" class="mb-2 text-sm text-danger" role="alert">{{ job.error }}</p>
            <p v-if="job.width_warning" class="mb-2 text-sm text-warn">{{ job.width_warning }}</p>
            <p v-if="job.sandbox_path" class="mb-2 text-xs text-paper-mute">
              {{ t('sandbox') }}: <span class="font-mono ltr">{{ job.sandbox_path }}</span>
            </p>
            <JsonView :value="job" />
          </div>
        </li>
      </ul>
    </GlassCard>
  </div>
</template>

<script setup lang="ts">
import type { JobRecord } from '~/composables/useApi'
import { normalizeFa } from '~/utils/format'

const { t, when, num } = useT()
const api = useApi()
const route = useRoute()
const router = useRouter()
const auth = useAuth()

const jobs = ref<JobRecord[]>([])
const stateFilter = ref((route.query.state as string) || 'all')
const printerFilter = ref((route.query.printer as string) || 'all')
const siteFilter = ref((route.query.site as string) || 'all')
const search = ref((route.query.q as string) || '')
const expanded = ref<string | null>(null)

const printers = computed(() => [...new Set(jobs.value.map((job) => job.printer))].sort())
const sites = computed(() => [...new Set(jobs.value.map((job) => job.origin).filter((site): site is string => !!site))].sort())

const filtered = computed(() => {
  const term = normalizeFa(search.value.trim().toLowerCase())
  return jobs.value.filter((job) => {
    if (stateFilter.value !== 'all' && job.state !== stateFilter.value) return false
    if (printerFilter.value !== 'all' && job.printer !== printerFilter.value) return false
    if (siteFilter.value !== 'all' && (job.origin ?? '') !== siteFilter.value) return false
    if (term) {
      const haystack = normalizeFa(`${job.job_id ?? ''} ${job.origin ?? ''} ${job.printer}`.toLowerCase())
      if (!haystack.includes(term)) return false
    }
    return true
  })
})

async function load() {
  jobs.value = await api.jobs(200).catch(() => [])
}

watch([stateFilter, printerFilter, siteFilter, search], () => {
  router.replace({
    query: {
      ...(stateFilter.value !== 'all' ? { state: stateFilter.value } : {}),
      ...(printerFilter.value !== 'all' ? { printer: printerFilter.value } : {}),
      ...(siteFilter.value !== 'all' ? { site: siteFilter.value } : {}),
      ...(search.value ? { q: search.value } : {}),
    },
  })
})

async function clearHistory() {
  if (!auth.requireUnlock()) return
  if (!window.confirm(t('clearConfirm'))) return
  try {
    await api.clearJobs()
    jobs.value = []
    toast('ok', t('clearHistory'))
  } catch (e) {
    toast('error', e instanceof Error ? e.message : String(e))
  }
}

onMounted(load)
</script>
