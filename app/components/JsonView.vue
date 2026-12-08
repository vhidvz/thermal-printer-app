<template>
  <pre class="code-block ltr max-h-80 overflow-auto">{{ pretty }}</pre>
</template>

<script setup lang="ts">
const props = defineProps<{ value: unknown }>()
const pretty = computed(() => JSON.stringify(props.value, null, 2))
</script>
