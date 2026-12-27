/**
 * What the library tells the reader: a code and its values, so that an application writes them in
 * its own language (`describe`), and their text in English, the default.
 */

/**
 * Texts in English, by code, `{name}` standing for a value of the message.
 */
const ENGLISH = {
  // Errors of the settings
  'setting-unknown': '{path} is unknown: use {known}',
  'setting-type': '{path} is {given}: give {expected}',
  'setting-missing': '{path} is missing: give {expected}',
  'period-and-part': '{path} has both "period" and "part": give one of them',

  // Errors of the question
  'compute-some':
    '"{field}" has no computation, another measure has one: give one to each, or to none',
  'compute-unknown': '"{compute}" is unknown: this source computes {known}',
  'group-without-compute':
    '{group} given without a computation: say what to compute, with compute: "sum" for example',
  'group-unknown': 'this source cannot group by {group}',

  // Errors of the data
  'data-type':
    'the data is {given}: give a list of rows, [{ month: "2026-01" }], or an object of columns, { month: ["2026-01"] }',
  'data-row':
    'row {row} is {given}, without names of columns: give a list of rows, [{ month: "2026-01" }], or an object of columns, { month: ["2026-01"] }',
  'data-column':
    '"{field}" holds {given}, not a list of values: give a list of rows, [{ month: "2026-01" }], or an object of columns, { month: ["2026-01"] }',
  'data-lengths': 'columns of different lengths: {lengths}',
  'bins-elsewhere': 'bins go with X alone, in line, bar and histogram charts',
  'column-unknown': 'no column "{field}": the rows have {known}',
  'column-twice': 'two measures of "{field}": rows cannot tell them apart, answer with columns',
  'value-type': '"{field}" holds {given} in row {row}: a value is a number, a text or null',
  'value-number': '"{field}" holds {given} in row {row}, not a number',
  'value-date': '"{field}" holds {given} in row {row}, not a date',
  'share-negative': '"{x}" has a negative value, which has no share: use stack "value"',
  'log-and-stack': 'a stack starts at 0, which a logarithmic axis does not have: use one of them',
  'point-twice': '{count} values for {point}: say what to compute, with compute: "sum" for example',
  'pie-negative': '"{name}" has a negative value, which no slice can show: use bars',
  'pie-one-figure': 'a pie draws one figure, {count} given: leave one in "y"',
  'pie-series': 'a pie has no series: give this column in "levels"',
  'ranking-one-figure': 'a ranking follows one figure, {count} given: leave one in "y"',
  'radar-few': 'a radar needs three values of X at least, {count} given: use bars',
  'funnel-one-figure': 'a funnel follows one figure, {count} given: leave one in "y"',
  'funnel-series': 'a funnel has no series: leave "series" out',
  'funnel-negative': '"{name}" has a negative value, which no step can show: use bars',
  'unit-one-figure': 'a unit chart draws one figure, {count} given: leave one in "y"',
  'heatmap-one-figure': 'a heatmap draws one figure, {count} given: leave one in "y"',
  'gauge-rings': 'a gauge has a ring per value of X or per measure, not both: leave one in "y"',
  'gauge-series': 'a gauge has no series: give this column in "x"',
  'gauge-needle': 'a needle shows one figure, {count} given: use the shape "arc"',
  'gauge-bounds': 'the dial goes from {min} to {max}: give a greatest value above the lowest one',
  'unit-negative': '"{name}" has a negative value, which no mark can count: use bars',
  'unit-too-many': '{count} marks: at most {most}, raise "perMark"',
  'unit-whole': 'the parts add up to {sum}, more than the whole given, {whole}',
  'shape-path': 'the path of a shape cannot be read: "{path}"',
  'heatmap-calendar-days': 'a calendar needs days on X: group the dates with period: "day"',
  'heatmap-calendar-series': 'a calendar has no series: leave "series" out',
  'sankey-one-figure': 'a Sankey draws one figure, {count} given: leave one in "y"',
  'sankey-negative': '"{name}" has a negative value, which no flow can show: use bars',
  'sankey-too-many': '{count} flows: a Sankey draws {most} at most',
  'sankey-loop': 'the flows go in a loop, which has no beginning: {names}',
  'table-type': 'the source answered with {given}, not with a table',
  'table-columns': 'the source answered with {given} columns, {expected} asked',
  'table-bins': 'the source answered with {given} as bins: give the bounds of each row',
  'read-failed': 'the figures could not be read: {reason}',

  // Told by the tooltip, or by a screen reader
  total: 'Total',
  others: 'Others ({count})',
  'sankey-received': 'Received',
  'sankey-sent': 'Sent',
  'ranking-more': 'and {count} more',
  'ranking-difference': 'Difference with the first',
  'share-of': 'Share of {name}',
  'share-of-total': 'Share of the total',
  'line-summary': 'Lines of {names}, from {first} to {last}',
  'bar-summary': 'Bars of {names}, from {first} to {last}',
  'histogram-summary': 'Histogram of {names}, from {first} to {last}',
  'radar-summary': 'Radar of {names}, from {first} to {last}',
  'funnel-summary': 'Funnel of {names}, from {first} to {last}',
  'gauge-summary': 'Gauge of {names}, from {first} to {last}',
  'unit-summary': 'Units of {names}, from {first} to {last}',
  'heatmap-summary': 'Heatmap of {names}, from {first} to {last}',
  'unit-rest': 'Rest',
  'gauge-target': 'Target',
  'sankey-summary': 'Flows of {measure}: {names}',
  'ranking-podium-summary': 'Ranking of {measure}: {names}',
  'ranking-summary': 'Ranks of {measure}, from {first} to {last}, in the end: {names}',
  'pie-summary': 'Pie of {measure}: {names}',

  // Told beside the drawing
  waiting: 'Reading the figures…',
  empty: 'Nothing to draw',
  'date-missing': 'Rows left out for want of a date: {count}',
  'number-missing': 'Rows left out for want of a number: {count}',
  'value-missing': 'Left out for want of a value: {count}',
  'sankey-end-missing': 'Flows left out for want of a source or of a target: {count}',
  'bins-beyond-bounds': 'Rows left out, beyond the bounds of the bins: {count}',
  'periods-not-filled': 'Too many periods or bins: those without data are not shown',
  'dates-together': 'Dates from {from} to {to}, taken together',
  'periods-partial': 'Incomplete: {names}',
  'unit-one-mark': '1 mark = {value}',
  'heatmap-no-data': 'No data',
  'gauge-beyond-bounds': 'Values beyond the bounds of the dial: {count}',
  'heatmap-beyond-bounds': 'Values beyond the bounds of the colors: {count}',
  'axes-beyond-bounds': 'Values beyond the bounds of the axes: {count}',
  'log-left-out': 'Points left out, 0 or below on a logarithmic axis: {count}',
  'reference-beyond-bounds': 'Fixed line beyond the axes: {names}',
  crowded: 'Hard to read: {count} categories',
  'pie-many-levels': 'Hard to read: {count} levels',
  'pie-not-additive': 'Slices added up from "{compute}": their total is not that of the data',
  reduced: 'Reduced to what the screen can show, peaks kept: {count} points',
} as const

/**
 * Code of a message.
 */
export type MessageCode = keyof typeof ENGLISH

/**
 * A message: its code, or that of a note of the source, and its values.
 */
export interface ChartMessage {
  code: MessageCode | (string & {})
  values: Readonly<Record<string, number | string>>
}

/**
 * Writes a message in English. A code of a source the library does not know shows as it is, with
 * its values, rather than nothing.
 *
 * @param message Message to write.
 */
export function describeInEnglish(message: ChartMessage): string {
  const { code, values } = message
  if (!Object.hasOwn(ENGLISH, code)) {
    return [code, ...Object.values(values)].join(' ')
  }
  return ENGLISH[code as MessageCode].replace(/\{(\w+)\}/g, (whole, name: string) =>
    Object.hasOwn(values, name) ? String(values[name]) : whole,
  )
}

/**
 * An error that a chart shows in its place, and that a source of one's own can throw.
 */
export class ChartError extends Error {
  /**
   * The message, to write it in another language.
   */
  readonly detail: ChartMessage

  /**
   * @param code Code of the message.
   * @param values Values of the message.
   */
  constructor(code: ChartMessage['code'], values: ChartMessage['values'] = {}) {
    const detail = { code, values }
    super(describeInEnglish(detail))
    this.name = 'ChartError'
    this.detail = detail
  }
}

/**
 * Names a value in a message: its text when it is short, else its type.
 *
 * @param value Value given in place of the one expected.
 */
export function nameOf(value: unknown): string {
  if (value === null || value === undefined || typeof value === 'number') return String(value)
  if (typeof value === 'boolean') return String(value)
  if (typeof value === 'string') {
    return value.length > 40 ? `"${value.slice(0, 40)}…"` : `"${value}"`
  }
  if (Array.isArray(value)) return 'a list'
  return typeof value === 'object' ? 'an object' : `a ${typeof value}`
}
