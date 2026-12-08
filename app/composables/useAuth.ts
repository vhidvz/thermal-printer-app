import { inTauri, invoke, type AuthStatus } from './useApi'

const EMPTY: AuthStatus = { password_set: false, unlocked: true, idle_minutes: 15 }

export function useAuth() {
  const status = useState<AuthStatus>('auth-status', () => ({ ...EMPTY }))
  const promptUnlock = useState<boolean>('auth-prompt', () => false)

  async function refresh() {
    if (!inTauri()) return
    try {
      status.value = await invoke<AuthStatus>('auth_status')
    } catch {
      /* kept as it was */
    }
  }

  async function unlock(password: string) {
    status.value = await invoke<AuthStatus>('auth_unlock', { password })
    promptUnlock.value = false
  }

  async function lock() {
    status.value = await invoke<AuthStatus>('auth_lock')
  }

  async function setPassword(current: string | null, next: string) {
    status.value = await invoke<AuthStatus>('auth_set_password', { current, next })
  }

  async function removePassword(current: string) {
    status.value = await invoke<AuthStatus>('auth_remove_password', { current })
  }

  /** True when a change may proceed; otherwise opens the unlock dialog. */
  function requireUnlock(): boolean {
    if (!status.value.password_set || status.value.unlocked) return true
    promptUnlock.value = true
    return false
  }

  return { status, promptUnlock, refresh, unlock, lock, setPassword, removePassword, requireUnlock }
}
