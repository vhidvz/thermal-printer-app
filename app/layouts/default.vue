<script setup lang="ts">
import type { Health } from '~/composables/useApi'
const { t, lang, setLang } = useT()
const api = useApi()
const health = ref<Health | null>(null)
const down = ref(false)
const address = ref('')

const startupProblem = ref<string | null>(null)

async function refresh() {
  try {
    health.value = await api.health()
    down.value = false
    startupProblem.value = null
  } catch {
    down.value = true
    // The API cannot explain its own absence; inside the app, the Rust side can.
    if ('__TAURI_INTERNALS__' in window) {
      const { invoke } = await import('@tauri-apps/api/core')
      startupProblem.value = await invoke<string | null>('startup_problem').catch(() => null)
    }
  }
}

onMounted(async () => {
  address.value = await api.base()
  await refresh()
  const timer = setInterval(refresh, 5000)
  onBeforeUnmount(() => clearInterval(timer))
})

const nav = [
  { to: '/', key: 'overview' },
  { to: '/printers', key: 'printers' },
  { to: '/jobs', key: 'jobs' },
  { to: '/settings', key: 'settings' },
  { to: '/guide', key: 'guide' },
] as const
</script>

<template>
  <div class="flex min-h-screen">
    <aside class="w-56 shrink-0 border-e border-rule bg-ink p-5 text-paper">
      <div class="mb-8 flex items-center gap-3">
        <img src="/icon.png" alt="" class="h-9 w-9 rounded-md" />
        <strong class="text-lg">{{ t('app') }}</strong>
      </div>
      <nav class="flex flex-col gap-1">
        <NuxtLink
          v-for="item in nav"
          :key="item.to"
          :to="item.to"
          class="rounded-md px-3 py-2 text-sm text-paper/80 hover:bg-white/10"
          active-class="bg-white/15! text-white!"
        >
          {{ t(item.key) }}
        </NuxtLink>
      </nav>
      <div class="mt-10 text-xs text-paper/70">
        <p v-if="down" role="status">{{ t('problem') }}: API</p>
        <p v-else role="status">{{ t('listening') }}<br /><span dir="ltr">{{ address }}</span></p>
        <p v-if="health" class="mt-1" dir="ltr">v{{ health.version }}</p>
      </div>
      <div class="mt-6 flex gap-2 text-xs">
        <button
          v-for="option in [{ code: 'fa', label: 'فارسی' }, { code: 'en', label: 'English' }] as const"
          :key="option.code"
          class="rounded-md border px-2 py-1"
          :class="lang === option.code ? 'border-paper bg-paper text-ink' : 'border-paper/30 text-paper/80 hover:border-paper/60'"
          :aria-pressed="lang === option.code"
          @click="setLang(option.code)"
        >
          {{ option.label }}
        </button>
      </div>
    </aside>
    <main class="flex-1 p-8">
      <p v-if="health?.problem" class="panel mb-6 border-warn text-warn" role="alert">{{ t('problem') }}: {{ health.problem }}</p>
      <p v-if="down && startupProblem" class="panel mb-6 border-crimson text-crimson" role="alert" dir="auto">{{ t('problem') }}: {{ startupProblem }}</p>
      <slot />
    </main>
  </div>
</template>
