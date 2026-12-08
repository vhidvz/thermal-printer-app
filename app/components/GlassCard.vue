<template>
  <div class="glass" :class="pad ? 'p-6' : ''">
    <slot />
  </div>
</template>

<script setup lang="ts">
withDefaults(defineProps<{ pad?: boolean }>(), { pad: true })
</script>
