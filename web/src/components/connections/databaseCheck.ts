/**
 * Result of the test of a database held in files, as the "Vérification"
 * step of a creation shows it: its tone, its sentence and the fixes it
 * offers, from its input (what is asked: an existing file, a new one,
 * memory) and the state the server tested.
 *
 * The test tells the state of each database, the main one included, even
 * when the main one cannot be opened (`docs/ROADMAP-SQLITE.md`, decision 7): a
 * missing database does not prevent saving, a session opening without it,
 * except the main one, without which no session opens.
 */
import type { DatabaseState } from '@/api/generated/DatabaseState'
import { type Message, connectMessage } from '@/api/messages'
import type { Tone } from '@/components/ui/tones'
import { formatBytes } from '@/utils/format'

import type { DatabaseInput } from './connectionForm'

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
  return count === 1 ? '1 base à revoir, ci-dessous.' : `${count} bases à revoir, ci-dessous.`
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
  const without = main
    ? 'Sans elle, aucune session ne s’ouvre.'
    : 'Les sessions s’ouvriront sans elle.'
  const removable: DatabaseFix[] = main ? [] : ['remove']
  if (state === undefined) {
    return { tone: 'info', text: 'Non testée.', fixes: [] }
  }
  if (state.status === 'open') {
    if (input.origin === 'memory') {
      return { tone: 'info', text: 'En mémoire : vide à chaque session.', fixes: [] }
    }
    if (input.origin === 'new') {
      return {
        tone: 'error',
        text: 'Le fichier existe déjà : l’enregistrement sera refusé.',
        fixes: ['open', ...removable],
      }
    }
    // DuckDB has no journal mode: it always writes a WAL.
    const journal = state.journal_mode === '' ? '' : `, journal ${state.journal_mode}`
    const read_only = state.read_only ? ', en lecture seule' : ''
    return {
      tone: 'success',
      text: `Ouverte : ${formatBytes(state.bytes)}${journal}${read_only}.`,
      fixes: [],
    }
  }
  const { failure } = state
  if (failure.reason === 'file_not_found') {
    if (input.origin === 'new') {
      return { tone: 'info', text: 'Créée vide à l’enregistrement.', fixes: [] }
    }
    const creatable: DatabaseFix[] = state.location.scheme === 'file' ? ['create'] : []
    return {
      tone: main ? 'error' : 'warning',
      text: `Introuvable. ${without}`,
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
