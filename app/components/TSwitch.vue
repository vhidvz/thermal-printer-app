<template>
  <label class="flex cursor-pointer items-center gap-3 text-sm text-paper-dim">
    <button
      type="button"
      role="switch"
      :aria-checked="modelValue"
      :disabled="disabled"
      class="relative h-6 w-11 shrink-0 rounded-full border transition-colors"
      :class="modelValue ? 'border-brass-500/50 bg-brass-500/30' : 'border-line-bright bg-ink-800'"
      @click="$emit('update:modelValue', !modelValue)"
    >
      <span
        class="absolute top-0.5 size-4.5 rounded-full transition-all"
        :class="modelValue ? 'start-6 bg-brass-300' : 'start-0.5 bg-paper-mute'"
        style="width: 1.125rem; height: 1.125rem"
      />
    </button>
    <span v-if="label">{{ label }}</span>
  </label>
</template>

<script setup lang="ts">
defineProps<{ modelValue: boolean; label?: string; disabled?: boolean }>()
defineEmits<{ 'update:modelValue': [boolean] }>()
</script>
