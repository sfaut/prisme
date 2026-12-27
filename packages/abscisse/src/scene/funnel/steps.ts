/**
 * The steps of a funnel: their figures, their shares, and what their drawings have in common.
 */

import { limitOf } from '../../settings/words'
import type { Value } from '../../contracts/data'
import { ChartError, type ChartMessage } from '../../messages'
import type { Boxed } from '../boxes'
import { textOfX } from '../kinds'
import { colorOf } from '../legend'
import type { Model } from '../model'
import type { Note } from '../notes'
import type { Box } from '../room'
import type { Setting } from '../setting'
import { FONT_SIZE, type Shape } from '../shapes'
import { notesOfDates } from '../whole'

/**
 * A step of a funnel, and its line or its column, where the pointer finds it.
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

  /**
   * Its bar.
   */
  mark: Box
}

/**
 * A step before it has a place.
 */
export type Figure = Omit<Step, 'box' | 'mark'>

/**
 * What a funnel is drawn from, whatever its direction.
 */
export interface FunnelInput {
  steps: readonly Figure[]
  room: Box
  setting: Setting

  /**
   * Texts of each step: its figure, its share of the first one, empty when it is not asked for, and
   * its share of the one before.
   */
  texts: readonly { figure: string; part: string; rate: string }[]
}

/**
 * A funnel drawn, and the place of its steps.
 */
export interface FunnelDrawing {
  shapes: Shape[]
  placed: Step[]
}

/**
 * Height that a line of text needs.
 */
export const TEXT_HEIGHT = FONT_SIZE + 2

/**
 * Room between two bars: at most without a text in it, and as a share of the room of a step.
 */
export const STEP_GAP = 24
export const SHARE = 0.4

/**
 * How light the shape between two steps is.
 */
export const JOINT = { 'fill-opacity': 0.25 }

/**
 * The steps with a figure, and their shares.
 *
 * @param model Figures.
 * @param setting Settings and texts.
 * @throws ChartError When a figure is negative.
 */
export function stepsOf(model: Model, setting: Setting): Figure[] {
  const { spec, format } = setting
  const { field = '' } = spec.x ?? {}
  const color = colorOf(model, 0, setting)
  const steps: Figure[] = []
  model.x.forEach((x, place) => {
    const value = model.series[0]?.values[place] ?? null
    if (value === null) return
    const name = textOfX(model, place, (one) => format(one, field, 'label'))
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
 * Writes the texts of each step.
 *
 * @param steps Steps.
 * @param setting Settings and texts.
 */
export function textsOf(steps: readonly Figure[], setting: Setting): FunnelInput['texts'] {
  const { spec, options, format } = setting
  const { field = '' } = spec.y[0] ?? {}
  const { shares } = options.funnel
  const [first, previous] = [shares !== 'previous', shares !== 'first'].map(
    (asked) => asked && shares !== 'none',
  )
  return steps.map(({ value, ofFirst, ofPrevious }, index) => ({
    figure: format(value, field, 'label'),
    part: !first
      ? ''
      : index === 0
        ? format(100, field, 'share')
        : writeShare(ofFirst, field, setting),
    rate: !previous || index === 0 ? '' : writeShare(ofPrevious, field, setting),
  }))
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
 * What a funnel must tell: what it leaves out, and too many steps to read.
 *
 * @param model Figures.
 * @param count Steps drawn.
 * @param setting Settings and texts.
 */
export function notesOfFunnel(model: Model, count: number, setting: Setting): Note[] {
  const { options, describe } = setting
  const without = model.x.length - count
  const messages: ChartMessage[] = [
    ...model.notes.map(({ code, count: rows }) => ({ code, values: { count: rows } })),
    ...(without > 0 ? [{ code: 'value-missing', values: { count: without } }] : []),
    ...(count > limitOf(options.crowdedAbove) ? [{ code: 'crowded', values: { count } }] : []),
  ]
  const { together, partial } = notesOfDates([model.x[0], model.x.at(-1)], model.extent, setting)
  return [
    ...together,
    ...messages.map((message) => ({ text: describe(message), warning: true })),
    ...partial,
  ]
}
