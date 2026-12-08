<template>
  <GlassCard>
    <SectionHead :title="t('checklist')" />
    <ul class="space-y-3">
      <li v-for="step in steps" :key="step.key">
        <NuxtLink
          :to="step.to"
          class="flex items-center gap-3 rounded-xl px-2 py-1.5 text-sm transition-colors hover:bg-white/[0.03]"
        >
          <span
            class="flex size-5 shrink-0 items-center justify-center rounded-full border text-[0.625rem]"
            :class="step.done ? 'border-ok/40 bg-ok/10 text-ok' : 'border-line-bright text-paper-mute'"
            aria-hidden="true"
          >
            <svg v-if="step.done" width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round">
              <path d="m5 12 5 5 9-9" />
            </svg>
            <span v-else>{{ step.number }}</span>
          </span>
          <span :class="step.done ? 'text-paper-dim line-through decoration-ok/40' : 'text-paper'">
            {{ t(step.key) }}
          </span>
          <span v-if="step.done" class="ms-auto text-[0.6875rem] text-ok">{{ t('done') }}</span>
        </NuxtLink>
      </li>
    </ul>
  </GlassCard>
</template>

<script setup lang="ts">
import type { Health, JobRecord } from '~/composables/useApi'

const props = defineProps<{ health: Health | null; jobs: JobRecord[]; origins: string[] }>()
const { t } = useT()
const { num } = useT()

const steps = computed(() =>
  [
    {
      key: 'checklistPrinter' as const,
      done: (props.health?.printers.length ?? 0) > 0,
      to: '/printers',
    },
    {
      key: 'checklistTest' as const,
      done: props.jobs.some((job) => job.source !== 'print'),
      to: '/printers',
    },
    {
      key: 'checklistSite' as const,
      done: props.origins.length > 0,
      to: '/access',
    },
    {
      key: 'checklistPrint' as const,
      done: props.jobs.some((job) => job.source === 'print' && job.origin),
      to: '/jobs',
    },
  ].map((step, index) => ({ ...step, number: num(index + 1) })),
)
</script>
