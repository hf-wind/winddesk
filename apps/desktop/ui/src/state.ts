/** Renderer-facing state contains metadata only; credentials never cross this boundary. */
export interface MediaPreview {
  title: string | null
  artist: string | null
  album: string | null
  kind: string
  playing: boolean
  positionMs: number | null
  durationMs: number | null
}

export interface DeskState {
  storageFault?: boolean
  connected: boolean
  apiUrl: string | null
  deviceName: string | null
  mediaEnabled: boolean
  sharing: boolean
  autostart: boolean
  status: string
  error: string | null
  preview: MediaPreview | null
  revision: number
}

export type Commands = {
  pair_device: {apiUrl: string; code: string; deviceName: string}
  set_media_enabled: {enabled: boolean}
  set_sharing: {enabled: boolean}
  disconnect_device: undefined
  set_autostart: {enabled: boolean}
  refresh_preview: undefined
  get_state: undefined
}

export interface Bridge {
  command<K extends keyof Commands>(command: K, args: Commands[K]): Promise<DeskState>
  subscribe(onState: (state: DeskState) => void): Promise<() => void>
}

export const newerState = (current: DeskState | null, next: DeskState) =>
  current === null || next.revision >= current.revision ? next : current

export function validateEndpoint(value: string): string | null {
  try {
    const url = new URL(value.trim())
    if (url.username || url.password || url.hash || url.search) return null
    const loopback = ['localhost', '127.0.0.1', '[::1]'].includes(url.hostname)
    if (url.protocol !== 'https:' && !(url.protocol === 'http:' && loopback)) return null
    return url.href.replace(/\/+$/, '')
  } catch {
    return null
  }
}

export function formatTime(ms: number | null): string | null {
  if (ms === null || !Number.isFinite(ms) || ms < 0) return null
  const seconds = Math.floor(ms / 1000)
  const hours = Math.floor(seconds / 3600)
  const minutes = Math.floor(seconds / 60) % 60
  const remainder = String(seconds % 60).padStart(2, '0')
  return hours ? `${hours}:${String(minutes).padStart(2, '0')}:${remainder}` : `${minutes}:${remainder}`
}

export function playbackFraction(preview: MediaPreview): number | null {
  const {positionMs: p, durationMs: d} = preview
  if (p === null || d === null || !Number.isFinite(p) || !Number.isFinite(d) || p < 0 || d <= 0) return null
  return Math.min(p / d, 1)
}
