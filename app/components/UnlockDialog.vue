<template>
  <Teleport to="body">
    <div
      v-if="auth.promptUnlock.value"
      class="fixed inset-0 z-50 flex items-center justify-center bg-ink-950/70 p-6 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      :aria-label="t('unlock')"
      @click.self="close"
    >
      <form class="glass w-full max-w-sm p-6" @submit.prevent="submit">
        <p class="data-label mb-2">{{ t('security') }}</p>
        <h2 class="display mb-2 text-2xl text-paper">{{ t('unlock') }}</h2>
        <p class="mb-5 text-sm text-paper-mute">{{ t('securityHelp') }}</p>
        <label class="mb-1 block text-sm text-paper-dim" for="unlock-password">{{ t('password') }}</label>
        <input
          id="unlock-password"
          v-model="password"
          type="password"
          class="field"
          autocomplete="current-password"
          autofocus
          dir="ltr"
        />
        <p v-if="error" class="mt-3 text-sm text-danger" role="alert">{{ error }}</p>
        <div class="mt-5 flex gap-2">
          <button type="submit" class="btn-primary flex-1" :disabled="busy">
            {{ busy ? t('loading') : t('unlock') }}
          </button>
          <button type="button" class="btn-ghost" @click="close">{{ t('cancel') }}</button>
        </div>
      </form>
    </div>
  </Teleport>
</template>

<script setup lang="ts">
const { t } = useT()
const auth = useAuth()
const password = ref('')
const busy = ref(false)
const error = ref('')

function close() {
  auth.promptUnlock.value = false
  password.value = ''
  error.value = ''
}

async function submit() {
  busy.value = true
  error.value = ''
  try {
    await auth.unlock(password.value)
    password.value = ''
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e)
  } finally {
    busy.value = false
  }
}
</script>
