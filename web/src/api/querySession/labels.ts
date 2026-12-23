/**
 * Texts of a result for the interface, in the language shown (the keys
 * `results.*` of `src/locales`): the default label of its tab, its row
 * count, what a statement did, its warnings.
 */

import { i18n } from '@/i18n'

import type { NoticeLevel } from '../generated/NoticeLevel'
import type { OutcomeCounts } from '../generated/OutcomeCounts'
import type { StatementOutcome } from '../generated/StatementOutcome'
import type { StatementVerb } from '../generated/StatementVerb'

const t = i18n.global.t

/**
 * Number in the notation of the language shown (`5 000` in French).
 *
 * @param value Number.
 */
function formatted(value: number): string {
  return value.toLocaleString(i18n.global.locale.value)
}

/**
 * Default label of a result tab, without a name given by the user:
 * "Result No. 3". Also the name of its downloaded files.
 *
 * @param ordinal Number of the tab, from 1.
 */
export function resultLabel(ordinal: number): string {
  return t('results.tab_label', { ordinal })
}

/**
 * Formats the number of rows of a result, for its status bar: "5,000
 * rows", or, when a user filter keeps only some of them, "120 / 5,000
 * rows".
 *
 * @param loaded Number of rows received.
 * @param kept Number of rows the user filter keeps, `null` without a filter.
 */
export function formatRowCount(loaded: number, kept: number | null): string {
  const total = t('results.row_count', { count: formatted(loaded) }, loaded)
  return kept === null ? total : `${formatted(kept)} / ${total}`
}

/**
 * Kinds of count of the rows of a statement: what happened to them.
 */
type RowKind =
  'inserted' | 'replaced' | 'changed' | 'unchanged' | 'deleted' | 'ignored' | 'affected'

/**
 * Formats a number of rows with what happened to them: "no rows
 * inserted", "1 row inserted", "3 rows inserted".
 *
 * @param count Number of rows.
 * @param kind What happened to them.
 */
function countedRows(count: number, kind: RowKind): string {
  const values = { count: formatted(count) }
  switch (kind) {
    case 'inserted':
      return t('results.rows.inserted', values, count)
    case 'replaced':
      return t('results.rows.replaced', values, count)
    case 'changed':
      return t('results.rows.changed', values, count)
    case 'unchanged':
      return t('results.rows.unchanged', values, count)
    case 'deleted':
      return t('results.rows.deleted', values, count)
    case 'ignored':
      return t('results.rows.ignored', values, count)
    case 'affected':
      return t('results.rows.affected', values, count)
  }
}

/**
 * Count of the next rows of a summary, the noun left out: "1 modified",
 * "2 unchanged".
 *
 * @param count Number of rows.
 * @param kind What happened to them.
 */
function shortCount(count: number, kind: RowKind): string {
  const values = { count: formatted(count) }
  switch (kind) {
    case 'inserted':
      return t('results.short.inserted', values, count)
    case 'replaced':
      return t('results.short.replaced', values, count)
    case 'changed':
      return t('results.short.changed', values, count)
    case 'unchanged':
      return t('results.short.unchanged', values, count)
    case 'deleted':
      return t('results.short.deleted', values, count)
    case 'ignored':
      return t('results.short.ignored', values, count)
    case 'affected':
      return t('results.short.affected', values, count)
  }
}

/**
 * Kind of count of the rows each verb names, when its engine reports only
 * the number of rows affected.
 */
const VERB_KINDS: Partial<Record<StatementVerb, RowKind>> = {
  insert: 'inserted',
  update: 'changed',
  delete: 'deleted',
}

/**
 * Counts of the rows, in the order the summary gives them. `matched` stands
 * apart: it holds the rows changed and unchanged.
 */
const COUNTED: Exclude<keyof OutcomeCounts, 'matched'>[] = [
  'inserted',
  'replaced',
  'changed',
  'unchanged',
  'deleted',
  'ignored',
]

/**
 * Summary of the rows counted by what happened to them: "1 row inserted,
 * 1 modified, 1 unchanged", "2 rows modified out of 3 found"; `null`
 * when the engine counted none. The counts at 0 are left out, unless all
 * are: "no rows modified".
 *
 * @param counts Counts the engine reported.
 */
function countsSummary(counts: OutcomeCounts): string | null {
  if (counts.matched !== null && counts.changed !== null) {
    return t('results.of_found', {
      counted: countedRows(counts.changed, 'changed'),
      found: t('results.found', { count: formatted(counts.matched) }, counts.matched),
    })
  }
  const known = COUNTED.flatMap((kind) => {
    const count = counts[kind]
    return count === null ? [] : [{ count, kind }]
  })
  const [first] = known
  if (first === undefined) {
    return null
  }
  const shown = known.filter(({ count }) => count > 0)
  const [lead, ...rest] = shown.length > 0 ? shown : [first]
  return [
    countedRows(lead!.count, lead!.kind),
    ...rest.map(({ count, kind }) => shortCount(count, kind)),
  ].join(', ')
}

/**
 * Summary of what a statement without rows did, from its verb and from the
 * fields its engine reported, without knowing the engine: the counts of the
 * rows when the engine gives them ("1 row inserted, 1 ignored"), else its
 * number of affected rows named by the verb ("3 rows inserted"). A number
 * whose meaning depends on the engine (a `REPLACE`, an upsert, a change of
 * the schema that copies rows) says "affected"; without any count,
 * "Query run". A change only started, which may still fail, is told as such.
 *
 * @param verb What the statement does to the data.
 * @param outcome What its engine reported.
 */
export function outcomeSummary(verb: StatementVerb, outcome: StatementOutcome): string {
  if (outcome.started_only) {
    return t('results.started')
  }
  const affected = outcome.affected
  if (verb === 'truncate') {
    return t('results.truncated_table')
  }
  const counted = countsSummary(outcome.counts)
  if (counted !== null) {
    return capitalized(counted)
  }
  if (affected === null) {
    return t('results.executed')
  }
  const kind = VERB_KINDS[verb]
  if (kind !== undefined) {
    return capitalized(countedRows(affected, kind))
  }
  if (affected === 0) {
    return t('results.executed')
  }
  return capitalized(countedRows(affected, 'affected'))
}

/**
 * Auto-increment id of the row the statement inserted, for the summary: "Inserted
 * id: 42" for one row, "First inserted id: 42" for several; `null`
 * without an id.
 *
 * @param outcome What the engine reported.
 */
export function insertedIdLabel(outcome: StatementOutcome): string | null {
  if (outcome.inserted_id === null) {
    return null
  }
  const several = (outcome.counts.inserted ?? 1) > 1
  return several
    ? t('results.first_inserted_id', { id: outcome.inserted_id })
    : t('results.inserted_id', { id: outcome.inserted_id })
}

/**
 * Name of each level of a notice of the engine, before its code.
 */
export const NOTICE_LABELS: Record<NoticeLevel, () => string> = {
  note: () => t('results.notice.note'),
  warning: () => t('results.notice.warning'),
  error: () => t('results.notice.error'),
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
 * Formats a number of warnings: "1 warning", "3 warnings".
 *
 * @param count Number of warnings, notes included.
 */
export function formatWarnings(count: number): string {
  return t('results.warnings', { count: formatted(count) }, count)
}

/**
 * Text with its first letter in upper case.
 *
 * @param text Text, not empty.
 */
function capitalized(text: string): string {
  return `${text.charAt(0).toUpperCase()}${text.slice(1)}`
}
