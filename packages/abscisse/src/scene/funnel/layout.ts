/**
 * Layout of a funnel: what is left of a quantity from one step to the next. Each step is a bar in
 * the middle of its line, as wide as its figure; between two of them, what goes from one to the
 * other, and its share. The name of the step is on the left, its figure and its share of the first
 * one on the right.
 */

import type { Value } from '../../contracts/data'
import { ChartError, type ChartMessage } from '../../messages'
import type { Boxed } from '../boxes'
import { writeX } from '../kinds'
import { colorOf } from '../legend'
import type { Model } from '../model'
import { type Note, writeNotes } from '../notes'
import { GAP, type Setting } from '../setting'
import { FONT_SIZE, type Scene, type Shape, textAt } from '../shapes'
import { cut } from '../texts'
import { tellDates } from '../whole'

/**
 * Largest share of the width that the names take.
 */
const WIDEST = 0.28

/**
 * Room between two bars: at most, and as a share of the height of a step.
 */
const BETWEEN = 24
const SHARE = 0.4

/**
 * Largest height of a bar.
 */
const HIGHEST = 72

/**
 * Height that a line of text needs.
 */
const LINE = FONT_SIZE + 2

/**
 * A step of a funnel, and its line, where the pointer finds it.
 */
export interface Step extends Boxed {
  x: Value
  name: string
  color: string
  value: number

  /**
   * Shares of the first step and of the one before, from 0 to 100; `null` for the first step, or
   * for a share of 0.
   */
  ofFirst: number | null
  ofPrevious: number | null

  /**
   * Name of the step before.
   */
  previous: string
}

/**
 * Places a funnel.
 *
 * @param model Figures.
 * @param setting Settings, size and texts.
 * @throws ChartError When a figure is negative.
 */
export function layoutFunnel(model: Model, setting: Setting): Omit<Scene, 'series'> {
  const { spec, options, size, theme, measure, format, above = 0 } = setting
  const { joined, shares } = options.funnel
  const { field = '' } = spec.y[0] ?? {}
  const steps = stepsOf(model, setting)
  const notes = writeNotes(tell(model, steps.length, setting), setting)
  const room = { top: above + 2, bottom: Math.max(above + 3, size.height - notes.height - 2) }

  const figures = steps.map(({ value }) => format(value, field, 'label'))
  const asked = shares === 'first' || shares === 'both'
  const parts = steps.map(({ ofFirst }, index) =>
    !asked ? '' : index === 0 ? format(100, field, 'share') : writeShare(ofFirst, field, setting),
  )
  const widest = (texts: readonly string[]) => Math.ceil(Math.max(0, ...texts.map(measure)))
  const names = steps.map(({ name }) => cut(name, size.width * WIDEST, measure))
  const partWidth = widest(parts)
  const left = widest(names) + 2 * GAP
  const figureEnd = size.width - (partWidth === 0 ? 0 : partWidth + 2 * GAP)
  const right = Math.max(left + 1, figureEnd - widest(figures) - 2 * GAP)
  const middle = (left + right) / 2

  const count = steps.length
  const slot = (room.bottom - room.top) / Math.max(1, count)
  const gap = count < 2 ? 0 : Math.min(BETWEEN, slot * SHARE)
  const height = Math.max(1, Math.min(HIGHEST, slot - gap))
  const pitch = height + gap
  const top = room.top + Math.max(0, room.bottom - room.top - pitch * count + gap) / 2
  const highest = Math.max(...steps.map(({ value }) => value))
  const widthOf = (value: number) => (highest > 0 ? ((right - left) * value) / highest : 0)
  // Too many steps for their texts: one in two, in three... keeps its own.
  const every = Math.max(1, Math.ceil(LINE / pitch))

  const placed = steps.map((step, index): Step => {
    const y = top + index * pitch
    const box = { left: 0, right: size.width, top: y - gap / 2, bottom: y + height + gap / 2 }
    return { ...step, box }
  })
  const shapes = placed.flatMap((step, index): Shape[] => {
    const y = top + index * pitch
    const width = widthOf(step.value)
    const base = y + height / 2 + FONT_SIZE / 3
    const next = placed[index + 1]
    const written = index % every === 0
    const radius = Math.min(options.bar.radius, height / 2, width / 2)
    const bar = { x: middle - width / 2, y, width, height, rx: radius, fill: step.color }
    const rate =
      next !== undefined && gap >= LINE && (shares === 'previous' || shares === 'both')
        ? writeShare(next.ofPrevious, field, setting)
        : ''
    return [
      ...(next === undefined || !joined
        ? []
        : [flowTo(middle, y + height, gap, [width, widthOf(next.value)], step.color)]),
      { name: 'rect', attributes: bar },
      ...(written
        ? [
            textAt(0, base, names[index] ?? '', theme.text),
            textAt(figureEnd, base, figures[index] ?? '', theme.text, 'end'),
          ]
        : []),
      ...(written && partWidth > 0
        ? [textAt(size.width, base, parts[index] ?? '', theme.muted, 'end')]
        : []),
      ...(rate === ''
        ? []
        : [textAt(middle, y + height + gap / 2 + FONT_SIZE / 3, rate, theme.text, 'middle')]),
    ]
  })
  return { ...size, shapes: [...shapes, ...notes.shapes], spots: [], plot: null, funnel: placed }
}

/**
 * The steps with a figure, and their shares.
 *
 * @param model Figures.
 * @param setting Settings and texts.
 * @throws ChartError When a figure is negative.
 */
function stepsOf(model: Model, setting: Setting): Omit<Step, 'box'>[] {
  const { spec, format } = setting
  const { field = '' } = spec.x ?? {}
  const color = colorOf(model, 0, setting)
  const steps: Omit<Step, 'box'>[] = []
  model.x.forEach((x, place) => {
    const value = model.series[0]?.values[place] ?? null
    if (value === null) return
    const name = writeX(model, place, (one) => format(one, field, 'label'))
    if (value < 0) throw new ChartError('funnel-negative', { name })
    const [first, previous] = [steps[0], steps.at(-1)]
    steps.push({
      x,
      name,
      color,
      value,
      ofFirst: shareOf(value, first?.value),
      ofPrevious: shareOf(value, previous?.value),
      previous: previous?.name ?? '',
    })
  })
  return steps
}

/**
 * Share of a figure in another one, `null` without one, or when it is 0.
 *
 * @param value Figure.
 * @param whole The other one.
 */
function shareOf(value: number, whole: number | undefined): number | null {
  return whole === undefined || whole === 0 ? null : (100 * value) / whole
}

/**
 * Writes a share, a dash when there is none.
 *
 * @param share Share.
 * @param field Column of the figures.
 * @param setting Texts.
 */
function writeShare(share: number | null, field: string, { format }: Setting): string {
  return share === null ? '–' : format(share, field, 'share')
}

/**
 * What goes from a step to the next one: a lighter shape, from the width of one to that of the
 * other.
 *
 * @param middle Middle of the bars.
 * @param top Bottom of the first bar.
 * @param height Room between both.
 * @param widths Widths of both.
 * @param color Color of the bars.
 */
function flowTo(
  middle: number,
  top: number,
  height: number,
  [from, to]: readonly [number, number],
  color: string,
): Shape {
  const bottom = top + height
  const d = `M${middle - from / 2},${top}H${middle + from / 2}L${middle + to / 2},${bottom}H${middle - to / 2}Z`
  return { name: 'path', attributes: { d, fill: color, 'fill-opacity': 0.25 } }
}

/**
 * What a funnel must tell: what it leaves out, and too many steps to read.
 *
 * @param model Figures.
 * @param count Steps drawn.
 * @param setting Settings and texts.
 */
function tell(model: Model, count: number, setting: Setting): Note[] {
  const { options, describe } = setting
  const without = model.x.length - count
  const messages: ChartMessage[] = [
    ...model.notes.map(({ code, count: rows }) => ({ code, values: { count: rows } })),
    ...(without > 0 ? [{ code: 'without-value', values: { count: without } }] : []),
    ...(options.legible > 0 && count > options.legible
      ? [{ code: 'crowded', values: { count } }]
      : []),
  ]
  const { together, partial } = tellDates([model.x[0], model.x.at(-1)], model.extent, setting)
  return [
    ...together,
    ...messages.map((message) => ({ text: describe(message), warning: true })),
    ...partial,
  ]
}
