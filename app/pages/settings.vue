<template>
  <div>
    <PageHeader :kicker="t('settings')" :title="t('settings')" :lede="t('settingsLede')" />

    <div class="grid gap-6 lg:grid-cols-2">
      <!-- general -->
      <GlassCard>
        <SectionHead :title="t('general')" />
        <div class="space-y-4">
          <label class="block">
            <span class="data-label mb-1 block">{{ t('language') }}</span>
            <select :value="lang" class="field" @change="setLanguage(($event.target as HTMLSelectElement).value as 'fa' | 'en')">
              <option value="fa">فارسی</option>
              <option value="en">English</option>
            </select>
          </label>
          <label class="block">
            <span class="data-label mb-1 block">{{ t('appearance') }}</span>
            <select :value="appearance" class="field" @change="setAppearance(($event.target as HTMLSelectElement).value)">
              <option value="auto">{{ t('fxAuto') }}</option>
              <option value="on">{{ t('fxOn') }}</option>
              <option value="off">{{ t('fxOff') }}</option>
            </select>
          </label>
          <div class="flex items-start justify-between gap-4">
            <div>
              <p class="text-sm text-paper">{{ t('autostart') }}</p>
              <p class="mt-1 text-xs leading-relaxed text-paper-mute">{{ t('autostartHelp') }}</p>
            </div>
            <TSwitch :model-value="autostart" @update:model-value="setAutostart" />
          </div>
        </div>
      </GlassCard>

      <!-- API -->
      <GlassCard>
        <SectionHead :title="t('api')" :note="shell.host.value" />
        <label class="block">
          <span class="data-label mb-1 block">{{ t('port') }}</span>
          <div class="flex gap-2">
            <input v-model.number="port" type="number" min="1024" max="65535" class="field ltr" dir="ltr" />
            <button type="button" class="btn-primary shrink-0" :disabled="busy" @click="applyPort">
              {{ t('applyNow') }}
            </button>
          </div>
        </label>
        <p class="mt-2 text-xs text-paper-mute">{{ t('portHelp') }}</p>
      </GlassCard>

      <!-- updates -->
      <GlassCard>
        <SectionHead :title="t('updates')" />
        <div class="mb-4 flex items-center justify-between gap-4">
          <span class="text-sm text-paper">{{ t('autoCheck') }}</span>
          <TSwitch :model-value="updateAuto" @update:model-value="setUpdateAuto" />
        </div>
        <UpdatePanel />
      </GlassCard>

      <!-- install -->
      <GlassCard v-if="shell.packageKind.value === 'appimage'">
        <SectionHead :title="t('installMenu')" />
        <p class="mb-4 text-xs leading-relaxed text-paper-mute">{{ t('installMenuHelp') }}</p>
        <p v-if="install.info.value?.image_path" class="mb-3 text-xs text-paper-dim">
          {{ t('installedAt') }}: <span class="font-mono ltr">{{ install.info.value.image_path }}</span>
        </p>
        <div class="flex gap-2">
          <button v-if="!install.info.value?.menu_entry" type="button" class="btn-primary text-xs" @click="installMenu">
            {{ t('installMenu') }}
          </button>
          <button v-else type="button" class="btn-danger text-xs" @click="removeMenu">{{ t('removeMenu') }}</button>
        </div>
      </GlassCard>

      <!-- security -->
      <GlassCard>
        <SectionHead :title="t('security')" />
        <p class="mb-4 text-xs leading-relaxed text-paper-mute">{{ t('securityHelp') }}</p>
        <div class="space-y-3">
          <label v-if="auth.status.value.password_set" class="block">
            <span class="data-label mb-1 block">{{ t('currentPassword') }}</span>
            <input v-model="currentPassword" type="password" class="field ltr" dir="ltr" autocomplete="current-password" />
          </label>
          <label class="block">
            <span class="data-label mb-1 block">{{ auth.status.value.password_set ? t('newPassword') : t('password') }}</span>
            <input v-model="newPassword" type="password" class="field ltr" dir="ltr" autocomplete="new-password" />
          </label>
          <div class="flex gap-2">
            <button type="button" class="btn-primary text-xs" @click="setPassword">
              {{ auth.status.value.password_set ? t('changePassword') : t('setPassword') }}
            </button>
            <button v-if="auth.status.value.password_set" type="button" class="btn-danger text-xs" @click="removePassword">
              {{ t('removePassword') }}
            </button>
          </div>
          <label v-if="auth.status.value.password_set" class="block">
            <span class="data-label mb-1 block">{{ t('idleMinutes') }}</span>
            <div class="flex gap-2">
              <input v-model.number="idle" type="number" min="1" max="240" class="field ltr" dir="ltr" />
              <button type="button" class="btn-ghost shrink-0 text-xs" @click="saveIdle">{{ t('save') }}</button>
            </div>
          </label>
        </div>
      </GlassCard>

      <!-- data -->
      <GlassCard>
        <SectionHead :title="t('data')" />
        <p class="mb-4 text-xs leading-relaxed text-paper-mute">{{ t('diagnosticsHelp') }}</p>
        <div class="flex flex-wrap gap-2">
          <button type="button" class="btn-ghost text-xs" @click="exportDiagnostics">{{ t('diagnostics') }}</button>
          <button type="button" class="btn-ghost text-xs" @click="backup">{{ t('backup') }}</button>
          <label class="btn-ghost cursor-pointer text-xs">
            {{ t('restore') }}
            <input type="file" accept="application/json" class="hidden" @change="restore" />
          </label>
        </div>
        <div class="mt-4 flex flex-wrap gap-2 border-t hairline pt-4">
          <button type="button" class="btn-ghost text-xs" @click="reset('print-defaults')">{{ t('resetPrint') }}</button>
          <button type="button" class="btn-danger text-xs" @click="reset('all')">{{ t('resetAll') }}</button>
        </div>
        <p class="mt-2 text-xs text-paper-mute">{{ t('resetKept') }}</p>
      </GlassCard>

      <!-- about -->
      <GlassCard>
        <SectionHead :title="t('about')" />
        <dl class="space-y-2 text-sm">
          <div class="flex justify-between gap-4">
            <dt class="text-paper-mute">{{ t('currentVersion') }}</dt>
            <dd class="font-mono text-paper ltr">v{{ shell.version.value || '—' }}</dd>
          </div>
          <div class="flex justify-between gap-4">
            <dt class="text-paper-mute">{{ t('package') }}</dt>
            <dd class="font-mono text-paper ltr">{{ shell.packageKind.value }}</dd>
          </div>
          <div class="flex justify-between gap-4">
            <dt class="text-paper-mute">{{ t('configDir') }}</dt>
            <dd class="max-w-[60%] truncate font-mono text-[0.6875rem] text-paper-dim ltr">{{ shell.configDir.value }}</dd>
          </div>
          <div class="flex justify-between gap-4">
            <dt class="text-paper-mute">{{ t('license') }}</dt>
            <dd class="text-paper-dim">MIT</dd>
          </div>
        </dl>
        <button type="button" class="btn-ghost mt-4 text-xs" @click="openRepo">{{ t('repo') }}</button>
      </GlassCard>
    </div>
  </div>
</template>

<script setup lang="ts">
import type { SettingsInput } from '~/composables/useApi'
import { resetApiBase } from '~/composables/useApi'
import { detectWeakGpu, setReducedEffects } from '~/composables/useEffects'

const { t, lang, setLang } = useT()
const api = useApi()
const shell = useShell()
const store = useSettings()
const auth = useAuth()
const install = useInstall()

const form = ref<SettingsInput | null>(null)
const port = ref(14380)
const idle = ref(15)
const currentPassword = ref('')
const newPassword = ref('')
const busy = ref(false)

const appearance = computed(() => form.value?.appearance.reduced_effects ?? 'auto')
const autostart = computed(() => form.value?.autostart ?? false)
const updateAuto = computed(() => form.value?.update_auto ?? true)

function loadForm() {
  form.value = store.input()
  if (form.value) port.value = form.value.port
}

onMounted(async () => {
  await Promise.all([store.refresh(), auth.refresh(), install.refresh()])
  loadForm()
  idle.value = auth.status.value.idle_minutes
})

async function persist(next: SettingsInput) {
  busy.value = true
  try {
    await store.save(next)
    form.value = store.input()
    toast('ok', t('saved'))
  } catch (e) {
    toast('error', e instanceof Error ? e.message : String(e))
  } finally {
    busy.value = false
  }
}

function withForm(change: (input: SettingsInput) => void) {
  const input = store.input()
  if (!input) return
  change(input)
  return persist(input)
}

function setLanguage(value: 'fa' | 'en') {
  setLang(value)
  withForm((input) => (input.language = value))
}

function setAppearance(value: string) {
  setReducedEffects(value === 'auto' ? detectWeakGpu() : value === 'on')
  withForm((input) => (input.appearance.reduced_effects = value as 'auto' | 'on' | 'off'))
}

function setAutostart(value: boolean) {
  withForm((input) => (input.autostart = value))
}

function setUpdateAuto(value: boolean) {
  withForm((input) => (input.update_auto = value))
}

async function applyPort() {
  await withForm((input) => (input.port = port.value))
  await shell.refreshShell()
  toast('ok', t('serving'))
}

async function setPassword() {
  try {
    await auth.setPassword(auth.status.value.password_set ? currentPassword.value : null, newPassword.value)
    currentPassword.value = ''
    newPassword.value = ''
    toast('ok', t('saved'))
  } catch (e) {
    toast('error', e instanceof Error ? e.message : String(e))
  }
}

async function removePassword() {
  try {
    await auth.removePassword(currentPassword.value)
    currentPassword.value = ''
    toast('ok', t('saved'))
  } catch (e) {
    toast('error', e instanceof Error ? e.message : String(e))
  }
}

async function saveIdle() {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('auth_set_idle', { minutes: idle.value })
    await auth.refresh()
    toast('ok', t('saved'))
  } catch (e) {
    toast('error', e instanceof Error ? e.message : String(e))
  }
}

async function installMenu() {
  if (!auth.requireUnlock()) return
  try {
    await install.apply()
    toast('ok', t('installMenu'))
  } catch (e) {
    toast('error', e instanceof Error ? e.message : String(e))
  }
}

async function removeMenu() {
  if (!auth.requireUnlock()) return
  try {
    await install.remove()
    toast('ok', t('removeMenu'))
  } catch (e) {
    toast('error', e instanceof Error ? e.message : String(e))
  }
}

async function exportDiagnostics() {
  if (!auth.requireUnlock()) return
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    const path = await invoke<string>('diagnostics_export')
    toast('ok', path)
  } catch (e) {
    toast('error', e instanceof Error ? e.message : String(e))
  }
}

async function backup() {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    const data = await invoke<string>('console_backup')
    const bytes = Uint8Array.from(atob(data), (char) => char.charCodeAt(0))
    const url = URL.createObjectURL(new Blob([bytes], { type: 'application/json' }))
    const link = document.createElement('a')
    link.href = url
    link.download = `thermal-printer-backup-${new Date().toISOString().slice(0, 10)}.json`
    link.click()
    URL.revokeObjectURL(url)
  } catch (e) {
    toast('error', e instanceof Error ? e.message : String(e))
  }
}

async function restore(event: Event) {
  const file = (event.target as HTMLInputElement).files?.[0]
  if (!file) return
  try {
    const text = await file.text()
    const backup = JSON.parse(text) as { settings?: { printers?: { id: string; label?: string }[]; allowed_origins?: string[] } }
    const printers = backup.settings?.printers?.map((printer) => printer.id).join(', ') || t('none')
    const sites = backup.settings?.allowed_origins?.length ?? 0
    const currentPrinters = store.settings.value?.printers.map((printer) => printer.id).join(', ') || t('none')
    const summary =
      lang === 'fa'
        ? `این پشتیبان چاپگرها را به «${printers}» و سایت‌ها را به ${sites} نشانی تغییر می‌دهد (اکنون: ${currentPrinters}). ادامه می‌دهید؟`
        : `This backup changes the printers to “${printers}” and the sites to ${sites} addresses (now: ${currentPrinters}). Continue?`
    if (!window.confirm(summary)) return
    const base64 = btoa(String.fromCharCode(...new TextEncoder().encode(text)))
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('console_restore', { data: base64 })
    await store.refresh()
    loadForm()
    resetApiBase()
    await shell.refreshShell()
    toast('ok', t('saved'))
  } catch (e) {
    toast('error', e instanceof Error ? e.message : String(e))
  }
}

async function reset(scope: 'print-defaults' | 'all') {
  if (!auth.requireUnlock()) return
  if (!window.confirm(t(scope === 'print-defaults' ? 'resetPrintConfirm' : 'resetAllConfirm'))) return
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('console_reset', { scope })
    await store.refresh()
    loadForm()
    resetApiBase()
    await shell.refreshShell()
    toast('ok', t('saved'))
  } catch (e) {
    toast('error', e instanceof Error ? e.message : String(e))
  }
}

async function openRepo() {
  await openExternal('https://github.com/vhidvz/thermal-printer-app')
}
</script>
