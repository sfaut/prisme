/**
 * Icon of each kind of text cell, in the list of the cells and on a
 * folded cell. A SQL cell has none: its state and its source tell it.
 */
import { CodeXml, Pilcrow } from '@lucide/vue'
import type { Component } from 'vue'

import type { CellKind } from '@/api/generated/CellKind'

export const TEXT_ICONS: Record<Exclude<CellKind, 'sql'>, Component> = {
  markdown: Pilcrow,
  html: CodeXml,
}
