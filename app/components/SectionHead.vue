<template>
  <div class="mb-4 flex items-baseline justify-between gap-4">
    <h2 class="display text-xl text-paper">{{ title }}</h2>
    <span v-if="note" class="text-xs text-paper-mute">{{ note }}</span>
  </div>
</template>

<script setup lang="ts">
defineProps<{ title: string; note?: string }>()
</script>
