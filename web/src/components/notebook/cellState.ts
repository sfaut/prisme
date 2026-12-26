/**
 * State of a SQL cell as the notebook shows it: its color, that of the
 * banners (`tones.ts`), on its spine, in its header and in the list of the
 * cells (`docs/roadmaps/NOTEBOOK.md`, decision 31).
 */

import type { ShownState } from './cellLinks'

/**
 * Classes of a state, written out so that Tailwind finds them.
 */
export interface StateTone {
  /**
   * Background and text of the spine; `''` for a spine without color.
   */
  spine: string
  /**
   * Text of the state.
   */
  text: string
  /**
   * Dot of the list.
   */
  dot: string
}

/**
 * Classes of each state.
 */
export const STATE_TONES: Record<ShownState, StateTone> = {
  never: { spine: '', text: 'text-fg-secondary', dot: 'bg-fg-faint' },
  waiting: { spine: '', text: 'text-primary', dot: 'bg-primary/50' },
  running: { spine: 'bg-primary/15 text-primary', text: 'text-primary', dot: 'bg-primary' },
  success: { spine: '', text: 'text-fg-secondary', dot: 'bg-success' },
  error: { spine: 'bg-error/12 text-error', text: 'text-error', dot: 'bg-error' },
  outdated: { spine: 'bg-warning/12 text-warning', text: 'text-warning', dot: 'bg-warning' },
  stopped: { spine: 'bg-warning/12 text-warning', text: 'text-warning', dot: 'bg-warning' },
}
