<template>
  <div>
    <div class="mb-1.5 flex items-center justify-between gap-3">
      <span v-if="label" class="data-label">{{ label }}</span>
      <button type="button" class="text-xs text-brass-400 hover:text-brass-300" @click="copyText(command)">
        {{ t('copy') }}
      </button>
    </div>
    <pre class="code-block ltr">{{ command }}</pre>
  </div>
</template>

<script setup lang="ts">
defineProps<{ command: string; label?: string }>()
const { t } = useT()
</script>
