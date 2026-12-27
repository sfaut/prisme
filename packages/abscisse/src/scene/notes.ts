/**
 * What a drawing leaves out, cuts, reduces or shows in part, told in words under it.
 */

import { missingIn } from './stack'
import { given, limitOf } from '../settings/words'
import { type Ends, partialEnds, WHOLE } from '../dates/coverage'
import type { ChartMessage } from '../messages'
import { LINE_HEIGHT } from './xAxis'
import type { Along } from './along'
import { losesBars } from './bar/bars'
import type { Model } from './model'
import { isDense } from './reduce'
import type { Setting } from './setting'
import { figureAt, type Layer } from './stack'
import { type Shape, textAt } from './shapes'
import { wrap } from './texts'
import { hasBars } from './kinds'
import { HAIR } from './trace'

/**
 * Room under the last line.
 */
const UNDER = 4

/**
 * A sentence under the drawing.
 */
export interface Note {
  text: string

  /**
   * Whether it calls for care.
   */
  warning: boolean
}

/**
 * Writes notes at the bottom of a drawing, on as many lines as they need.
 *
 * @param notes Sentences.
 * @param setting Size, texts and colors.
 * @returns The height that the lines take, and their shapes.
 */
export function drawNotes(
  notes: readonly Note[],
  { size, measure, theme }: Setting,
): { height: number; shapes: Shape[] } {
  const lines = notes.flatMap(({ text, warning }) =>
    wrap(text, size.width, measure).map((line) => ({ line, warning })),
  )
  const shapes = lines.map(({ line, warning }, index) => {
    const y = size.height - UNDER - (lines.length - 1 - index) * LINE_HEIGHT
    return textAt(0, y, line, warning ? theme.warning : theme.muted)
  })
  return { height: lines.length * LINE_HEIGHT, shapes }
}

/**
 * What the drawing leaves out, cuts or shows in part, told under it.
 *
 * @param model Figures.
 * @param layers Figures placed.
 * @param along Places along X.
 * @param range First and last positions.
 * @param setting Settings and texts.
 * @param outside Names of the fixed lines that have no place.
 */
export function notesOf(
  model: Model,
  layers: readonly Layer[],
  along: Along,
  range: readonly [number, number],
  setting: Setting,
  outside: readonly string[] = [],
): { partial: Ends; notes: Note[] } {
  const { spec, options, format, describe } = setting
  const { x, y } = options.axes
  const { field = '', period, part } = spec.x ?? {}
  const notes = model.notes.map(({ code, count }): ChartMessage => ({ code, values: { count } }))
  const label = (value: string) => format(value, field, 'label')

  let partial = WHOLE
  const [first, last] = [model.x[0], model.x.at(-1)]
  const dated = period !== undefined && model.placing.kind === 'dates' && model.extent
  if (dated && typeof first === 'string' && typeof last === 'string') {
    partial = partialEnds([first, last], period, dated)
    const names = [partial.first < 1 ? first : '', partial.last < 1 && last !== first ? last : '']
    const shown = names.filter((name) => name !== '')
    // An interval alone has no line to dash: it is told in words. A bar is narrower.
    const alone = model.x.length === 1 && spec.kind === 'line'
    if (shown.length > 0 && (options.edges === 'full' || alone)) {
      const texts = shown.map(label).join(', ')
      notes.push({ code: 'periods-partial', values: { names: texts } })
    }
    if (options.edges === 'full') partial = WHOLE
  }

  const { positions } = along
  const bars = hasBars(spec)
  const { kind } = model.placing
  const logX = x.scale === 'log' && (kind === 'bins' || (!bars && kind === 'numbers'))
  let below = 0
  let beyond = 0
  const bounded = [x.min, x.max, y.min, y.max].some((bound) => bound !== 'auto')
  const missing = missingIn({ spec, options })
  if (bounded || logX || y.scale === 'log') {
    model.series.forEach((series, index) => {
      positions.forEach((position, place) => {
        if (figureAt(series, place, missing) === null) return
        const top = layers[index]?.top[place] as number
        if (!Number.isFinite(position) || (y.scale === 'log' && top <= 0)) below += 1
        else if (position < range[0] - HAIR || position > range[1] + HAIR) beyond += 1
        else if (top < (given(y.min) ?? -Infinity) || top > (given(y.max) ?? Infinity)) beyond += 1
      })
    })
  }
  if (below > 0) notes.push({ code: 'log-left-out', values: { count: below } })
  if (beyond > 0) notes.push({ code: 'axes-beyond-bounds', values: { count: beyond } })
  const lanes = spec.stack === undefined ? model.series.length : 1
  const dense = bars ? losesBars(along, lanes) : isDense(positions.length, range[1] - range[0])
  if (dense) {
    notes.push({ code: 'reduced', values: { count: positions.length } })
  }
  if (outside.length > 0) {
    notes.push({ code: 'reference-beyond-bounds', values: { names: outside.join(', ') } })
  }
  const { crowdedAbove } = options
  if (bars && kind !== 'dates' && kind !== 'bins' && model.x.length > limitOf(crowdedAbove)) {
    notes.push({ code: 'crowded', values: { count: model.x.length } })
  }
  const told = notes.map((message) => ({ text: describe(message), warning: true }))
  if (part === undefined || !model.extent) return { partial, notes: told }
  const [from, to] = [model.extent.from, model.extent.to].map((date) => label(date.slice(0, 10)))
  const values = { from: from as string, to: to as string }
  const together = { text: describe({ code: 'dates-together', values }), warning: false }
  return { partial, notes: [together, ...told] }
}
