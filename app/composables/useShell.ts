import { inTauri, invoke, type Health } from './useApi'

export interface AppInfo {
  version: string
  config_dir: string
  package: string
}

/** The app's own facts, read in-process; the API's address comes from Rust too. */
export function useShell() {
  const apiBase = useState<string>('api-base', () => 'http://127.0.0.1:14380')
  const serverUp = useState<boolean>('server-up', () => false)
  const startupProblem = useState<string | null>('startup-problem', () => null)
  const version = useState<string>('shell-version', () => '')
  const packageKind = useState<string>('package-kind', () => 'dev')
  const configDir = useState<string>('config-dir', () => '')

  async function refreshShell() {
    if (!inTauri()) {
      apiBase.value = new URLSearchParams(window.location.search).get('api') ?? apiBase.value
      return
    }
    try {
      const [base, problem, info] = await Promise.all([
        invoke<string>('api_base'),
        invoke<string | null>('startup_problem'),
        invoke<AppInfo>('app_info'),
      ])
      apiBase.value = base
      startupProblem.value = problem
      version.value = info.version
      packageKind.value = info.package
      configDir.value = info.config_dir
    } catch {
      /* the shell is not reachable; the API poll still reports */
    }
  }

  function noteHealth(health: Health | null) {
    serverUp.value = health !== null
    if (health) {
      version.value = health.version
      startupProblem.value = null
    }
  }

  const host = computed(() => apiBase.value.replace(/^https?:\/\//, ''))

  return { apiBase, host, serverUp, startupProblem, version, packageKind, configDir, refreshShell, noteHealth }
}
