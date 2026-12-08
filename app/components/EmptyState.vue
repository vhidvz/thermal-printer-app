<template>
  <div class="py-10 text-center">
    <p class="text-sm font-medium text-paper">{{ title }}</p>
    <p v-if="hint" class="mx-auto mt-1 max-w-[46ch] text-xs leading-relaxed text-paper-mute">{{ hint }}</p>
    <div v-if="$slots.actions" class="mt-4 flex justify-center gap-2">
      <slot name="actions" />
    </div>
  </div>
</template>

<script setup lang="ts">
defineProps<{ title: string; hint?: string }>()
</script>
