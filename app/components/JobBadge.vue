<script setup lang="ts">
import type { JobState } from '~/composables/useApi'
// A job's state is named, never shown by colour alone.
defineProps<{ state: JobState }>()
const { t } = useT()
const tone: Record<JobState, string> = {
  SPOOLED: 'text-ok',
  SENT: 'text-ok',
  SANDBOXED: 'text-graphite',
  FAILED: 'text-crimson',
}
</script>

<template>
  <span :class="tone[state]" class="font-medium">{{ t(state) }}</span>
</template>
