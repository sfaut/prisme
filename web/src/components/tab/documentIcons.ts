/**
 * Icon of each kind of document, the same wherever one is shown: its tab, the
 * list of the library, the menu that creates it.
 */
import { FileCode, Notebook } from '@lucide/vue'
import type { Component } from 'vue'

import type { DocumentEntry } from '@/stores/documents'

export const DOCUMENT_ICONS: Record<DocumentEntry['kind'], Component> = {
  editor: FileCode,
  notebook: Notebook,
}
