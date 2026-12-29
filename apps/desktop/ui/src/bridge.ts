import {invoke} from '@tauri-apps/api/core'
import {listen} from '@tauri-apps/api/event'
import type {Bridge, DeskState, Commands} from './state'

export const nativeBridge: Bridge = {
  command<K extends keyof Commands>(name: K, args: Commands[K]) {
    return invoke<DeskState>(name, args as Record<string, unknown> | undefined)
  },
  subscribe(onState) {
    return listen<DeskState>('winddesk-state', event => onState(event.payload))
  }
}
