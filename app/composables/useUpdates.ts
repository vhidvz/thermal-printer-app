import { inTauri, invoke, type UpdateInfo } from './useApi'
import { openExternal } from './useUi'

export interface UpdateProgress {
  step: string
  state: string
  message: string
}

export function useUpdates() {
  const info = useState<UpdateInfo | null>('update-info', () => null)
  const checking = useState<boolean>('update-checking', () => false)
  const busy = useState<boolean>('update-busy', () => false)
  const progress = useState<UpdateProgress[]>('update-progress', () => [])
  const error = useState<string | null>('update-error', () => null)

  async function check(manual = false) {
    if (!inTauri()) return
    if (!manual) {
      if (typeof navigator !== 'undefined' && !navigator.onLine) return
      try {
        const view = await invoke<{ update: { auto: boolean } }>('console_settings_get')
        if (!view.update.auto) return
      } catch {
        return
      }
    }
    checking.value = true
    error.value = null
    try {
      info.value = await invoke<UpdateInfo | null>('update_check', { manual })
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e)
    } finally {
      checking.value = false
    }
  }

  async function install() {
    if (!info.value) return
    busy.value = true
    error.value = null
    progress.value = []
    const { listen } = await import('@tauri-apps/api/event')
    const stop = await listen<UpdateProgress>('update://progress', (event) => {
      progress.value = [...progress.value, event.payload]
    })
    try {
      await invoke('update_install')
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e)
    } finally {
      stop()
      busy.value = false
    }
  }

  /**
   * The tray's check runs in Rust and announces what it found; without this listener a found
   * update never reaches the console, so the tray item looks dead.
   */
  async function watchAvailable() {
    if (!inTauri()) return () => {}
    const { listen } = await import('@tauri-apps/api/event')
    return listen<UpdateInfo>('update://available', (event) => {
      info.value = event.payload
    })
  }

  async function dismiss() {
    if (!info.value) return
    try {
      await invoke('update_dismiss', { version: info.value.version })
      info.value = null
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e)
    }
  }

  async function openRelease() {
    try {
      const url = await invoke<string>('update_release_url')
      await openExternal(url)
    } catch {
      await openExternal('https://github.com/vhidvz/thermal-printer-app/releases')
    }
  }

  return { info, checking, busy, progress, error, check, install, dismiss, openRelease, watchAvailable }
}
