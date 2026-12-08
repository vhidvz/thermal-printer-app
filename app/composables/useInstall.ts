import { inTauri, invoke, type MenuInstall } from './useApi'

export function useInstall() {
  const info = useState<MenuInstall | null>('menu-install', () => null)

  async function refresh() {
    if (!inTauri()) return
    try {
      info.value = await invoke<MenuInstall>('install_status')
    } catch {
      /* the screen stays as it was */
    }
  }

  async function apply() {
    info.value = await invoke<MenuInstall>('install_apply')
  }

  async function remove() {
    info.value = await invoke<MenuInstall>('install_remove')
  }

  return { info, refresh, apply, remove }
}
