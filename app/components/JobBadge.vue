<template>
  <span
    class="inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[0.6875rem] font-medium"
    :class="tone"
  >
    <span class="size-1.5 rounded-full bg-current" aria-hidden="true" />
    {{ t(state) }}
  </span>
</template>

<script setup lang="ts">
import type { JobState } from '~/composables/useApi'

const props = defineProps<{ state: JobState }>()
const { t } = useT()

const tone = computed(() => {
  switch (props.state) {
    case 'SPOOLED':
    case 'SENT':
      return 'border-ok/30 bg-ok/10 text-ok'
    case 'SANDBOXED':
      return 'border-info/30 bg-info/10 text-info'
    case 'IN_FLIGHT':
      return 'border-brass-500/30 bg-brass-500/10 text-brass-300'
    default:
      return 'border-danger/30 bg-danger/10 text-danger'
  }
})
</script>
