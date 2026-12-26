/**
 * Way to another cell of the notebook, provided by its page
 * (`NotebookPage.vue`) to what a cell shows.
 */

import type { InjectionKey } from 'vue'

export const GO_TO_CELL: InjectionKey<(cellId: number) => void> = Symbol('goToCell')
