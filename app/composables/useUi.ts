import { inTauri, invoke } from './useApi'

export interface Toast {
  id: number
  kind: 'ok' | 'error' | 'info'
  text: string
}

let toastSeq = 0

export const useToasts = () => useState<Toast[]>('toasts', () => [])

export function toast(kind: Toast['kind'], text: string) {
  const list = useToasts()
  const id = ++toastSeq
  list.value = [...list.value, { id, kind, text }]
  setTimeout(() => {
    list.value = list.value.filter((t) => t.id !== id)
  }, 4200)
}

export async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text)
    toast('ok', 'Copied')
  } catch {
    toast('error', 'Could not access the clipboard')
  }
}

export async function openExternal(url: string) {
  if (inTauri()) {
    try {
      await invoke('open_external', { url })
      return
    } catch {
      /* fall through to the browser */
    }
  }
  window.open(url, '_blank', 'noopener')
}
