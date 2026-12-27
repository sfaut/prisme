/**
 * Listeners of a chart.
 */

import type { ChartEvents } from '../contracts/chart'

/**
 * Listeners, by event.
 */
type Listeners = { [Name in keyof ChartEvents]: Set<(detail: ChartEvents[Name]) => void> }

/**
 * Tells the events of a chart to those who listen.
 */
export interface Emitter {
  on<Name extends keyof ChartEvents>(
    event: Name,
    listener: (detail: ChartEvents[Name]) => void,
  ): () => void
  emit<Name extends keyof ChartEvents>(event: Name, detail: ChartEvents[Name]): void
  clear(): void
}

/**
 * Makes an emitter without a listener.
 */
export function createEmitter(): Emitter {
  const listeners: Listeners = { pick: new Set(), state: new Set() }
  return {
    on(event, listener) {
      listeners[event].add(listener)
      return () => void listeners[event].delete(listener)
    },
    emit(event, detail) {
      for (const listener of [...listeners[event]]) {
        try {
          listener(detail)
        } catch (error) {
          // The error belongs to the application: it reaches its console, the chart goes on.
          queueMicrotask(() => {
            throw error
          })
        }
      }
    },
    clear() {
      for (const set of Object.values(listeners)) set.clear()
    },
  }
}
