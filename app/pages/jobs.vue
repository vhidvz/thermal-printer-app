<script setup lang="ts">
import type { JobRecord } from '~/composables/useApi'
const { t, when, num } = useT()
const api = useApi()
const jobs = ref<JobRecord[]>([])
const load = async () => (jobs.value = await api.jobs(200).catch(() => []))
onMounted(load)
</script>

<template>
  <section class="max-w-4xl">
    <div class="mb-6 flex items-center justify-between">
      <h1 class="text-2xl font-bold">{{ t('jobs') }}</h1>
      <button class="btn" @click="load">{{ t('retry') }}</button>
    </div>
    <p v-if="!jobs.length" class="text-sm text-graphite">{{ t('noJobs') }}</p>
    <table v-else class="panel w-full p-0! text-sm">
      <thead class="text-graphite">
        <tr class="border-b border-rule">
          <th class="p-3 text-start font-normal">{{ t('when') }}</th>
          <th class="p-3 text-start font-normal">{{ t('state') }}</th>
          <th class="p-3 text-start font-normal">{{ t('printer') }}</th>
          <th class="p-3 text-start font-normal">{{ t('rows') }}</th>
          <th class="p-3 text-start font-normal">{{ t('error') }}</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="job in jobs" :key="job.id" class="border-b border-rule last:border-0">
          <td class="p-3 whitespace-nowrap">{{ when(job.at) }}</td>
          <td class="p-3"><JobBadge :state="job.state" /></td>
          <td class="p-3" dir="auto">{{ job.printer || t('sandbox') }}</td>
          <td class="p-3">{{ num(job.rows) }}</td>
          <td class="p-3 text-crimson" dir="auto">{{ job.error }}</td>
        </tr>
      </tbody>
    </table>
  </section>
</template>
