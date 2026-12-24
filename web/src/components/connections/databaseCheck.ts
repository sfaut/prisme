/**
 * Result of the test of a database held in files, as the "Vérification"
 * step of a creation shows it: its tone, its sentence and the fixes it
 * offers, from its input (what is asked: an existing file, a new one,
 * memory) and the state the server tested.
 *
 * The test tells the state of each database, the main one included, even
 * when the main one cannot be opened (`docs/roadmaps/SQLITE.md`, decision 7): a
 * missing database does not prevent saving, a session opening without it,
 * except the main one, without which no session opens.
 */
import type { DatabaseState } from '@/api/generated/DatabaseState'
import { type Message, connectMessage } from '@/api/messages'
import type { Tone } from '@/components/ui/tones'
import { formatBytes } from '@/utils/format'

import type { DatabaseInput } from './connectionForm'
import { i18n } from '@/i18n'

const t = i18n.global.t

/**
 * Fix offered for a database: create its file at saving, open the file
 * that exists as it is, or remove the database from the connection.
 */
export type DatabaseFix = 'create' | 'open' | 'remove'

/**
 * Result of the test of a database.
 */
export interface DatabaseCheck {
  /**
   * Tone, that of the messages (`tones.ts`).
   */
  tone: Tone
  /**
   * Sentence that says the state, with the answer that explains a failure.
   */
  text: Message | string
  /**
   * Fixes offered, in the order shown.
   */
  fixes: DatabaseFix[]
}

/**
 * State tested of the database at `index` of the input, among `states`:
 * the test gives the state of each database in the order of the input, the
 * main one first.
 *
 * @param states States of the databases, as the test gave them.
 * @param index Rank of the database in the input.
 */
export function stateOf(states: DatabaseState[], index: number): DatabaseState | undefined {
  return states[index]
}

/**
 * Sentence that adds to the message of the test the databases to look at
 * again, those whose test warns or fails; `null` if none.
 *
 * @param inputs Inputs of the databases.
 * @param states Their states, as the test gave them.
 */
export function reviewText(inputs: DatabaseInput[], states: DatabaseState[]): string | null {
  const count = inputs.filter((input, index) => {
    const { tone } = checkOf(input, index === 0, stateOf(states, index))
    return tone === 'warning' || tone === 'error'
  }).length
  if (count === 0) {
    return null
  }
  return t('connections.check.review', { count }, count)
}

/**
 * Result of the test of a database.
 *
 * @param input Input of the database.
 * @param main Is it the main database, without which no session opens?
 * @param state Its state, as the test gave it; absent, it was not tested.
 */
export function checkOf(
  input: DatabaseInput,
  main: boolean,
  state: DatabaseState | undefined,
): DatabaseCheck {
  const without = main ? t('connections.check.without_main') : t('connections.check.without_other')
  const removable: DatabaseFix[] = main ? [] : ['remove']
  if (state === undefined) {
    return { tone: 'info', text: t('connections.check.untested'), fixes: [] }
  }
  if (state.status === 'open') {
    if (input.origin === 'memory') {
      return { tone: 'info', text: t('connections.check.memory'), fixes: [] }
    }
    if (input.origin === 'new') {
      return {
        tone: 'error',
        text: t('connections.check.exists'),
        fixes: ['open', ...removable],
      }
    }
    // DuckDB has no journal mode: it always writes a WAL.
    const journal =
      state.journal_mode === '' ? '' : t('connections.check.journal', { mode: state.journal_mode })
    const read_only = state.read_only ? t('connections.check.read_only') : ''
    return {
      tone: 'success',
      text: t('connections.check.opened', { size: formatBytes(state.bytes), journal, read_only }),
      fixes: [],
    }
  }
  const { failure } = state
  if (failure.reason === 'file_not_found') {
    if (input.origin === 'new') {
      return { tone: 'info', text: t('connections.check.created'), fixes: [] }
    }
    const creatable: DatabaseFix[] = state.location.scheme === 'file' ? ['create'] : []
    return {
      tone: main ? 'error' : 'warning',
      text: t('connections.check.not_found', { without }),
      fixes: [...creatable, ...removable],
    }
  }
  const message = connectMessage(failure)
  return {
    tone: main ? 'error' : 'warning',
    text: { ...message, text: message.text === '' ? without : `${message.text}\n${without}` },
    fixes: removable,
  }
}
