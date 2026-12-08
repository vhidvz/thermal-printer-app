import { inTauri, invoke, useApi, type SettingsInput, type SettingsView } from './useApi'

/** The console's settings, read and written through Tauri inside the app, HTTP in the browser. */
export function useSettings() {
  const settings = useState<SettingsView | null>('settings', () => null)
  const api = useApi()

  async function refresh() {
    try {
      settings.value = inTauri()
        ? await invoke<SettingsView>('console_settings_get')
        : await api.settings()
    } catch {
      settings.value = null
    }
  }

  function input(): SettingsInput | null {
    const current = settings.value
    if (!current) return null
    return {
      port: current.port,
      allowed_origins: [...current.allowed_origins],
      printers: current.printers.map((printer) => ({ ...printer })),
      default_printer: current.default_printer,
      mode: current.mode,
      threshold: current.threshold,
      cut: current.cut,
      feed_lines: current.feed_lines,
      autostart: current.autostart,
      language: current.language,
      appearance: { ...current.appearance },
      update_auto: current.update.auto,
    }
  }

  async function save(next: SettingsInput) {
    settings.value = inTauri()
      ? await invoke<SettingsView>('console_settings_put', { body: next })
      : await api.saveSettings(next)
  }

  return { settings, refresh, save, input }
}
