/**
 * Name of a cell: that of the table of its result, by which the other cells
 * read it (`docs/roadmaps/NOTEBOOK.md`, decision 13). The server refuses the
 * same ones (`crates/server/src/notebooks/cells.rs`).
 */

import { i18n } from '@/i18n'

/**
 * End of the name of the table of a result being received.
 */
const PARTIAL_SUFFIX = ' (partial)'

/**
 * Why a name is refused, for the user: it ends as the table of a result
 * being received, or another cell has it, case ignored.
 *
 * @param name Name being typed.
 * @param others Names of the other cells of the notebook.
 * @returns The message, `null` for a name accepted.
 */
export function cellNameRefusal(name: string, others: string[]): string | null {
  const typed = name.trim().toLowerCase()
  if (` ${typed}`.endsWith(PARTIAL_SUFFIX)) {
    return i18n.global.t('errors.describe.cell_name_reserved', { suffix: PARTIAL_SUFFIX.trim() })
  }
  const taken = others.find((other) => other.toLowerCase() === typed)
  return taken === undefined
    ? null
    : i18n.global.t('errors.describe.duplicate_cell_name', { name: taken })
}

/**
 * Do two names designate the same cell? The case is ignored.
 *
 * @param one Name.
 * @param other Other name.
 */
export function isSameName(one: string, other: string): boolean {
  return one.toLowerCase() === other.toLowerCase()
}
