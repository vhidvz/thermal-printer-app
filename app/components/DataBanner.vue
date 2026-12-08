<template>
  <div
    v-if="shell.startupProblem.value || health?.problem"
    class="mb-6 rounded-xl border border-danger/30 bg-danger/8 px-4 py-3 text-sm leading-relaxed text-danger"
    role="alert"
    dir="auto"
  >
    <span class="font-medium">{{ t('problem') }}:</span>
    {{ shell.startupProblem.value || health?.problem }}
  </div>
</template>

<script setup lang="ts">
import type { Health } from '~/composables/useApi'

const shell = useShell()
const health = useState<Health | null>('health', () => null)
const { t } = useT()
</script>
