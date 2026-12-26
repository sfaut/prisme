/**
 * Icon of each kind of cell, in the list of the cells and on a folded cell.
 */
import { CodeXml, Database, Pilcrow } from '@lucide/vue'
import type { Component } from 'vue'

import type { CellKind } from '@/api/generated/CellKind'

export const KIND_ICONS: Record<CellKind, Component> = {
  sql: Database,
  markdown: Pilcrow,
  html: CodeXml,
}
