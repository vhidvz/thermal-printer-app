<template>
  <header class="mb-8" data-reveal>
    <p class="kicker mb-3">{{ kicker }}</p>
    <div class="flex flex-wrap items-end justify-between gap-4">
      <div class="min-w-0">
        <h1 class="display text-[2.4rem] leading-[1.1] text-paper">{{ title }}</h1>
        <p v-if="lede" class="mt-3 max-w-[62ch] text-sm leading-relaxed text-paper-dim">{{ lede }}</p>
      </div>
      <div v-if="$slots.actions" class="flex shrink-0 gap-2">
        <slot name="actions" />
      </div>
    </div>
  </header>
</template>

<script setup lang="ts">
defineProps<{ kicker: string; title: string; lede?: string }>()
</script>
