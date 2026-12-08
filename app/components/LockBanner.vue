<template>
  <div
    v-if="auth.status.value.password_set && !auth.status.value.unlocked"
    class="mb-6 flex flex-wrap items-center justify-between gap-3 rounded-xl border border-brass-500/25 bg-brass-500/6 px-4 py-3 text-sm"
    role="status"
  >
    <span class="text-brass-300">{{ t('locked') }}</span>
    <button type="button" class="btn-ghost text-xs" @click="auth.promptUnlock.value = true">
      {{ t('unlock') }}
    </button>
  </div>
</template>

<script setup lang="ts">
const { t } = useT()
const auth = useAuth()
</script>
