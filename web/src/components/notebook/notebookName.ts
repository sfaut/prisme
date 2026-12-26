/**
 * Name of a notebook: that of its file, without the characters that Windows
 * forbids there (`docs/roadmaps/NOTEBOOK.md`, decision 9). The server refuses
 * the same ones (`crates/server/src/notebooks.rs`).
 */

import { i18n } from '@/i18n'

/**
 * Characters that Windows forbids in the name of a file.
 */
const FORBIDDEN_CHARACTERS = /[\\/:*?"<>|]/

/**
 * Why a name is refused, for the user: the first forbidden character it has.
 *
 * @param name Name being typed.
 * @returns The message, `null` for a name accepted.
 */
export function nameRefusal(name: string): string | null {
  const found = FORBIDDEN_CHARACTERS.exec(name)
  return found && i18n.global.t('errors.describe.name_character', { character: found[0] })
}
