<template>
  <div class="pointer-events-none fixed bottom-5 end-5 z-50 flex w-[320px] flex-col gap-2" aria-live="polite">
    <TransitionGroup name="toast">
      <div
        v-for="item in toasts"
        :key="item.id"
        class="glass pointer-events-auto flex items-start gap-2.5 px-4 py-3 text-sm"
      >
        <span
          class="mt-1 size-2 shrink-0 rounded-full"
          :class="{
            'bg-ok': item.kind === 'ok',
            'bg-danger': item.kind === 'error',
            'bg-info': item.kind === 'info',
          }"
        />
        <span class="text-paper-dim">{{ item.text }}</span>
      </div>
    </TransitionGroup>
  </div>
</template>

<script setup lang="ts">
const toasts = useToasts()
</script>

<style scoped>
.toast-enter-active,
.toast-leave-active {
  transition: all 0.35s var(--ease-swift);
}
.toast-enter-from {
  opacity: 0;
  transform: translateY(8px);
}
.toast-leave-to {
  opacity: 0;
  transform: translateX(12px);
}
</style>
