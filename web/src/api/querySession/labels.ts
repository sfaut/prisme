/**
 * Texts of a result for the interface, in French: the default label of its
 * tab, its row count, what a statement did, its warnings.
 */

import type { NoticeLevel } from '../generated/NoticeLevel'
import type { OutcomeCounts } from '../generated/OutcomeCounts'
import type { StatementOutcome } from '../generated/StatementOutcome'
import type { StatementVerb } from '../generated/StatementVerb'

/**
 * Default label of a result tab, without a name given by the user:
 * "Résultat No 3". Also the name of its downloaded files.
 *
 * @param ordinal Number of the tab, from 1.
 */
export function resultLabel(ordinal: number): string {
  return `Résultat No ${ordinal}`
}

/**
 * Formats the number of rows of a result, for its status bar: "5 000
 * lignes", or, when a user filter keeps only some of them, "120 / 5 000
 * lignes".
 *
 * @param loaded Number of rows received.
 * @param kept Number of rows the user filter keeps, `null` without a filter.
 */
export function formatRowCount(loaded: number, kept: number | null): string {
  const total = `${loaded.toLocaleString('fr-FR')} ${loaded > 1 ? 'lignes' : 'ligne'}`
  return kept === null ? total : `${kept.toLocaleString('fr-FR')} / ${total}`
}

/**
 * Participle of each verb whose count names the rows it changed: singular,
 * plural.
 */
const PARTICIPLES: Partial<Record<StatementVerb, [string, string]>> = {
  insert: ['insérée', 'insérées'],
  update: ['modifiée', 'modifiées'],
  delete: ['supprimée', 'supprimées'],
}

/**
 * Formats a number of rows with its participle: "aucune ligne insérée",
 * "1 ligne insérée", "3 lignes insérées".
 *
 * @param count Number of rows.
 * @param forms Participle, singular and plural.
 */
function countedRows(count: number, [one, many]: [string, string]): string {
  if (count === 0) {
    return `aucune ligne ${one}`
  }
  const rows = count > 1 ? 'lignes' : 'ligne'
  return `${count.toLocaleString('fr-FR')} ${rows} ${count > 1 ? many : one}`
}

/**
 * Counts of the rows, in the order the summary gives them, with their
 * participle: singular, plural. `matched` stands apart: it holds the rows
 * changed and unchanged.
 */
const COUNTED: [Exclude<keyof OutcomeCounts, 'matched'>, [string, string]][] = [
  ['inserted', ['insérée', 'insérées']],
  ['replaced', ['remplacée', 'remplacées']],
  ['changed', ['modifiée', 'modifiées']],
  ['unchanged', ['inchangée', 'inchangées']],
  ['deleted', ['supprimée', 'supprimées']],
  ['ignored', ['ignorée', 'ignorées']],
]

/**
 * Summary of the rows counted by what happened to them: "1 ligne insérée,
 * 1 modifiée, 1 inchangée", "2 lignes modifiées sur 3 trouvées"; `null`
 * when the engine counted none. The counts at 0 are left out, unless all
 * are: "aucune ligne modifiée".
 *
 * @param counts Counts the engine reported.
 */
function countsSummary(counts: OutcomeCounts): string | null {
  if (counts.matched !== null && counts.changed !== null) {
    const found = `${counts.matched.toLocaleString('fr-FR')} ${counts.matched > 1 ? 'trouvées' : 'trouvée'}`
    return `${countedRows(counts.changed, ['modifiée', 'modifiées'])} sur ${found}`
  }
  const known = COUNTED.flatMap(([key, forms]) => {
    const count = counts[key]
    return count === null ? [] : [{ count, forms }]
  })
  const [first] = known
  if (first === undefined) {
    return null
  }
  const shown = known.filter(({ count }) => count > 0)
  const [lead, ...rest] = shown.length > 0 ? shown : [first]
  return [
    countedRows(lead!.count, lead!.forms),
    ...rest.map(
      ({ count, forms: [one, many] }) =>
        `${count.toLocaleString('fr-FR')} ${count > 1 ? many : one}`,
    ),
  ].join(', ')
}

/**
 * Summary of what a statement without rows did, from its verb and from the
 * fields its engine reported, without knowing the engine: the counts of the
 * rows when the engine gives them ("1 ligne insérée, 1 ignorée"), else its
 * number of affected rows named by the verb ("3 lignes insérées"). A number
 * whose meaning depends on the engine (a `REPLACE`, an upsert, a change of
 * the schema that copies rows) says "concernées"; without any count,
 * "Requête exécutée".
 *
 * @param verb What the statement does to the data.
 * @param outcome What its engine reported.
 */
export function outcomeSummary(verb: StatementVerb, outcome: StatementOutcome): string {
  const affected = outcome.affected
  if (verb === 'truncate') {
    return 'Table vidée'
  }
  const counted = countsSummary(outcome.counts)
  if (counted !== null) {
    return capitalized(counted)
  }
  if (affected === null) {
    return 'Requête exécutée'
  }
  const participle = PARTICIPLES[verb]
  if (participle !== undefined) {
    return capitalized(countedRows(affected, participle))
  }
  if (affected === 0) {
    return 'Requête exécutée'
  }
  return capitalized(countedRows(affected, ['concernée', 'concernées']))
}

/**
 * Auto-increment id of the row the statement inserted, for the summary: "Id
 * inséré : 42" for one row, "Premier id inséré : 42" for several; `null`
 * without an id.
 *
 * @param outcome What the engine reported.
 */
export function insertedIdLabel(outcome: StatementOutcome): string | null {
  if (outcome.inserted_id === null) {
    return null
  }
  const several = (outcome.counts.inserted ?? 1) > 1
  return `${several ? 'Premier id inséré' : 'Id inséré'} : ${outcome.inserted_id}`
}

/**
 * Name of each level of a notice of the engine, before its code.
 */
export const NOTICE_LABELS: Record<NoticeLevel, string> = {
  note: 'Note',
  warning: 'Avertissement',
  error: 'Erreur',
}

/**
 * Number of warnings the engine counted beyond those it kept and sent: 0
 * when it sent them all, or none.
 *
 * @param outcome What the engine reported.
 */
export function droppedNotices(outcome: StatementOutcome): number {
  const counted = outcome.warnings ?? 0
  return outcome.notices.length === 0 ? 0 : Math.max(counted - outcome.notices.length, 0)
}

/**
 * Formats a number of warnings: "1 avertissement", "3 avertissements".
 *
 * @param count Number of warnings, notes included.
 */
export function formatWarnings(count: number): string {
  return `${count.toLocaleString('fr-FR')} ${count > 1 ? 'avertissements' : 'avertissement'}`
}

/**
 * Text with its first letter in upper case.
 *
 * @param text Text, not empty.
 */
function capitalized(text: string): string {
  return `${text.charAt(0).toUpperCase()}${text.slice(1)}`
}
