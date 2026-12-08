<template>
  <span
    class="inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[0.6875rem] font-medium"
    :class="classes[tone]"
  >
    <span class="size-1.5 rounded-full bg-current" aria-hidden="true" />
    {{ label }}
  </span>
</template>

<script setup lang="ts">
defineProps<{ tone: 'ok' | 'warn' | 'danger' | 'brass' | 'muted'; label: string }>()

const classes = {
  ok: 'border-ok/30 bg-ok/10 text-ok',
  warn: 'border-warn/30 bg-warn/10 text-warn',
  danger: 'border-danger/30 bg-danger/10 text-danger',
  brass: 'border-brass-500/30 bg-brass-500/10 text-brass-300',
  muted: 'border-line-bright bg-white/[0.02] text-paper-mute',
} as const
</script>
