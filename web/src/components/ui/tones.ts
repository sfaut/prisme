/**
 * Tones of the messages: the color and the icon of each one, the same in a
 * banner (`UiMessage`) and in a notification (`UiToaster`).
 */

import { CircleAlert, CircleCheckBig, CircleX, Info } from '@lucide/vue'
import type { Component } from 'vue'

/**
 * Tone of a message.
 */
export type Tone = 'info' | 'success' | 'warning' | 'error'

/**
 * Classes of a banner of each tone (its background and its text), the color
 * of its icon alone in a notification, and its icon; the classes written
 * out so that Tailwind finds them.
 */
export const TONES: Record<Tone, { banner: string; color: string; icon: Component }> = {
  info: { banner: 'bg-primary/15 text-primary', color: 'text-primary', icon: Info },
  success: { banner: 'bg-success/12 text-success', color: 'text-success', icon: CircleCheckBig },
  warning: { banner: 'bg-warning/12 text-warning', color: 'text-warning', icon: CircleAlert },
  error: { banner: 'bg-error/12 text-error', color: 'text-error', icon: CircleX },
}
