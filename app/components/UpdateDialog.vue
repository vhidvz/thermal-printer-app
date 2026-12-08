<template>
  <Teleport to="body">
    <div
      v-if="updates.info.value"
      class="fixed inset-0 z-50 flex items-center justify-center bg-ink-950/70 p-6 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      :aria-label="t('updates')"
    >
      <div class="glass w-full max-w-lg p-6">
        <p class="data-label mb-2">{{ t('app') }}</p>
        <h2 class="display mb-2 text-2xl text-paper">
          {{ t('updateAvailable') }} · {{ updates.info.value.version }}
        </h2>
        <p class="mb-4 text-sm leading-relaxed text-paper-mute">
          {{ lang === 'fa' ? 'نسخهٔ کنونی' : 'Current version' }}:
          <span class="font-mono ltr">{{ updates.info.value.current }}</span>
          <span v-if="updates.info.value.date" class="ms-2">· {{ updates.info.value.date }}</span>
        </p>
        <p v-if="updates.info.value.notes" class="code-block mb-4 max-h-40 overflow-auto">
          {{ updates.info.value.notes }}
        </p>

        <ol v-if="updates.progress.value.length" class="mb-4 space-y-1.5 text-sm" aria-live="polite">
          <li v-for="(step, index) in updates.progress.value" :key="index" class="flex items-start gap-2">
            <span class="mt-1.5 size-2 shrink-0 rounded-full bg-brass-500" />
            <span class="text-paper-dim">{{ step.message }}</span>
          </li>
        </ol>

        <p v-if="updates.error.value" class="mb-4 text-sm text-danger" role="alert">
          {{ updates.error.value }}
        </p>

        <div class="flex flex-wrap gap-2">
          <button type="button" class="btn-primary flex-1" :disabled="updates.busy.value" @click="updates.install()">
            {{ updates.busy.value ? t('loading') : t('installUpdate') }}
          </button>
          <button type="button" class="btn-ghost" :disabled="updates.busy.value" @click="updates.dismiss()">
            {{ t('cancel') }}
          </button>
          <button type="button" class="btn-ghost" @click="updates.openRelease()">{{ t('repo') }}</button>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<script setup lang="ts">
const { t, lang } = useT()
const updates = useUpdates()
</script>
