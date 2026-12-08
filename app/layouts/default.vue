<template>
  <div class="flex h-screen overflow-hidden">
    <GlowBackdrop />

    <!-- ------------------------------------------------------- sidebar -->
    <aside
      class="flex w-[232px] shrink-0 flex-col border-e hairline bg-ink-900/40 backdrop-blur-xl"
      aria-label="Primary"
    >
      <div class="flex items-center gap-3 px-5 pt-6 pb-8">
        <div
          class="flex size-9 items-center justify-center rounded-xl text-ink-950 shadow-glow-brass"
          style="background: linear-gradient(135deg, #e8c37a, #a87f3b)"
          aria-hidden="true"
        >
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M6 9V3h12v6" />
            <rect x="3" y="9" width="18" height="7" rx="2" />
            <path d="M7 16h10v5H7z" />
          </svg>
        </div>
        <div class="leading-tight">
          <div class="display text-[1.05rem] text-paper">{{ t('app') }}</div>
          <div class="text-[0.625rem] uppercase tracking-[0.3em] text-paper-mute">Print bridge</div>
        </div>

        <button
          v-if="auth.status.value.password_set"
          class="lock-pin ms-auto"
          :class="!auth.status.value.unlocked && 'lock-pin-locked'"
          type="button"
          :title="auth.status.value.unlocked ? t('lock') : t('unlock')"
          :aria-label="auth.status.value.unlocked ? t('lock') : t('unlock')"
          @click="toggleLock"
        >
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="3" y="11" width="18" height="11" rx="2" />
            <path v-if="auth.status.value.unlocked" d="M7 11V7a5 5 0 0 1 9.9-1" />
            <path v-else d="M7 11V7a5 5 0 0 1 10 0v4" />
          </svg>
        </button>
      </div>

      <nav class="flex-1 space-y-1 px-3" aria-label="Sections">
        <NuxtLink
          v-for="item in nav"
          :key="item.to"
          :to="item.to"
          class="nav-item"
          :class="{ 'nav-active': isActive(item.to) }"
        >
          <span v-html="item.icon" class="[&>svg]:size-[17px]" aria-hidden="true" />
          <span>{{ t(item.key) }}</span>
        </NuxtLink>

        <button class="nav-item w-full" type="button" @click="openDocs">
          <span aria-hidden="true">
            <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
              <path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20" />
              <path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z" />
            </svg>
          </span>
          <span>{{ t('apiDocs') }}</span>
          <svg class="ms-auto size-3 opacity-50" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
            <path d="M7 17 17 7M9 7h8v8" />
          </svg>
        </button>
      </nav>

      <div class="px-5 pb-5">
        <div class="glass-inset flex items-center gap-2.5 px-3.5 py-3">
          <span class="dot" :class="shell.serverUp.value ? 'bg-ok text-ok' : 'bg-danger text-danger'" />
          <div class="min-w-0 leading-tight">
            <div class="text-xs font-medium" :class="shell.serverUp.value ? 'text-paper-dim' : 'text-danger'">
              {{ shell.serverUp.value ? t('serving') : t('apiOffline') }}
            </div>
            <div class="truncate font-mono text-[0.6875rem] text-paper-mute tabular ltr">{{ shell.host.value }}</div>
            <div v-if="shell.version.value" class="mt-1 font-mono text-[0.6875rem] text-paper-mute ltr">v{{ shell.version.value }}</div>
          </div>
        </div>
      </div>
    </aside>

    <!-- --------------------------------------------------------- content -->
    <main class="min-w-0 flex-1 overflow-y-auto">
      <div class="mx-auto max-w-[1060px] px-8 pt-8 pb-20">
        <VersionNotice />
        <DataBanner />
        <LockBanner />
        <slot />
      </div>
    </main>

    <ToastHost />
    <UnlockDialog />
    <UpdateDialog />
  </div>
</template>

<script setup lang="ts">
import { inTauri, type Health } from '~/composables/useApi'

const route = useRoute()
const { t } = useT()
const api = useApi()
const shell = useShell()
const auth = useAuth()
const install = useInstall()
const updates = useUpdates()
const health = useState<Health | null>('health', () => null)

const nav = [
  {
    to: '/',
    key: 'dashboard',
    icon: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="7" height="9" rx="1.5"/><rect x="14" y="3" width="7" height="5" rx="1.5"/><rect x="14" y="12" width="7" height="9" rx="1.5"/><rect x="3" y="16" width="7" height="5" rx="1.5"/></svg>`,
  },
  {
    to: '/printers',
    key: 'printers',
    icon: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M6 9V3h12v6"/><rect x="3" y="9" width="18" height="7" rx="2"/><path d="M7 16h10v5H7z"/></svg>`,
  },
  {
    to: '/jobs',
    key: 'jobs',
    icon: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/></svg>`,
  },
  {
    to: '/access',
    key: 'access',
    icon: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M2 12h20M12 2a15 15 0 0 1 0 20 15 15 0 0 1 0-20z"/></svg>`,
  },
  {
    to: '/settings',
    key: 'settings',
    icon: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>`,
  },
  {
    to: '/guide',
    key: 'guide',
    icon: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M9.1 9a3 3 0 0 1 5.8 1c0 2-3 3-3 3"/><path d="M12 17h.01"/></svg>`,
  },
] as const

function isActive(to: string) {
  if (to === '/') return route.path === '/'
  return route.path.startsWith(to)
}

async function openDocs() {
  await openExternal(`${shell.apiBase.value}/api/docs`)
}

async function toggleLock() {
  if (auth.status.value.unlocked) {
    await auth.lock()
    toast('info', t('locked'))
  } else {
    auth.promptUnlock.value = true
  }
}

async function poll() {
  try {
    const fresh = await api.health()
    health.value = fresh
    shell.noteHealth(fresh)
    await auth.refresh()
  } catch {
    health.value = null
    shell.noteHealth(null)
    await shell.refreshShell()
  }
}

let lastActivity = Date.now()
const noteActivity = () => {
  lastActivity = Date.now()
}
const ACTIVITY_EVENTS = ['pointerdown', 'keydown', 'wheel'] as const

function checkIdle() {
  const { password_set, unlocked, idle_minutes } = auth.status.value
  if (!password_set || !unlocked || idle_minutes <= 0) return
  if (Date.now() - lastActivity >= idle_minutes * 60_000) {
    auth.lock()
    toast('info', t('locked'))
  }
}

let timer: ReturnType<typeof setInterval> | undefined
let idleTimer: ReturnType<typeof setInterval> | undefined
let firstCheck: ReturnType<typeof setTimeout> | undefined
let updateTimer: ReturnType<typeof setInterval> | undefined
let stopUpdateEvents: (() => void) | undefined
let stopInstallEvents: (() => void) | undefined

/**
 * A newer copy that was launched has already replaced the installed AppImage, while this window is
 * still the build it replaced. Say so, so the update is visible without a second download.
 */
async function watchInstallUpdated() {
  if (!inTauri()) return () => {}
  const { listen } = await import('@tauri-apps/api/event')
  return listen<string>('install://updated', (event) => {
    toast('info', `${t('installedUpdated')} v${event.payload} · ${t('switchToIt')}`)
  })
}

onMounted(async () => {
  await shell.refreshShell()
  await poll()
  await auth.refresh()
  await install.refresh()
  timer = setInterval(poll, 5000)
  idleTimer = setInterval(checkIdle, 15_000)
  ACTIVITY_EVENTS.forEach((event) => window.addEventListener(event, noteActivity, { passive: true }))
  firstCheck = setTimeout(() => updates.check(false), 10_000)
  updateTimer = setInterval(() => updates.check(false), 6 * 60 * 60 * 1000)
  stopUpdateEvents = await updates.watchAvailable()
  stopInstallEvents = await watchInstallUpdated()
})

onBeforeUnmount(() => {
  clearInterval(timer)
  clearInterval(idleTimer)
  clearTimeout(firstCheck)
  clearInterval(updateTimer)
  stopUpdateEvents?.()
  stopInstallEvents?.()
  ACTIVITY_EVENTS.forEach((event) => window.removeEventListener(event, noteActivity))
})
</script>

<style scoped>
.nav-item {
  display: flex;
  align-items: center;
  gap: 0.7rem;
  width: 100%;
  border-radius: 0.75rem;
  padding: 0.55rem 0.8rem;
  font-size: 0.85rem;
  color: var(--color-paper-dim);
  transition: color 0.25s, background 0.25s;
  cursor: pointer;
}
.nav-item:hover {
  color: var(--color-paper);
  background: rgb(255 255 255 / 0.04);
}
.nav-active {
  color: var(--color-brass-300);
  background: linear-gradient(270deg, rgb(201 160 85 / 0.12), rgb(201 160 85 / 0.03));
  box-shadow: inset -2px 0 0 var(--color-brass-500);
}
:global([dir='ltr']) .nav-active {
  background: linear-gradient(90deg, rgb(201 160 85 / 0.12), rgb(201 160 85 / 0.03));
  box-shadow: inset 2px 0 0 var(--color-brass-500);
}
.lock-pin {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  width: 2rem;
  height: 2rem;
  border-radius: 9999px;
  border: 1px solid var(--color-line-bright);
  background: rgb(8 10 16 / 0.55);
  color: var(--color-paper-mute);
  cursor: pointer;
  transition: color 0.2s, background 0.2s, border-color 0.2s;
}
.lock-pin:hover {
  color: var(--color-paper);
  background: rgb(255 255 255 / 0.07);
}
.lock-pin-locked {
  color: var(--color-brass-300);
  border-color: rgb(201 160 85 / 0.35);
  background: rgb(201 160 85 / 0.1);
}
</style>
