/// <reference types="vite/client" />

/**
 * Path on disk of the engine's WebAssembly module, for the tests (see `pivotEngine` in
 * `vite.config.ts`).
 */
declare module 'virtual:pivot-engine-path' {
  const path: string
  export default path
}

/**
 * Emojis of the Markdown cells: the package has no types of its own.
 */
declare module 'markdown-it-emoji' {
  import type { PluginWithOptions } from 'markdown-it'

  export const full: PluginWithOptions<{ shortcuts?: Record<string, string | string[]> }>
}
