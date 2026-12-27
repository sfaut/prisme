/**
 * Axis of the figures: its scale, and its values and lines when it stands on the left.
 */

import { given } from '../settings/words'
import { boundsOf, type Frame, type NumberScale, scaleNumbers } from './axes'
import { hasArea } from './line/lines'
import { valuesOfReferences } from './references'
import { GAP, type Setting } from './setting'
import { FONT_SIZE, type Shape, textAt } from './shapes'
import { hasBars, startsAtZero } from './kinds'
import type { Layer } from './stack'

/**
 * Number of values written along the axis of the figures.
 *
 * @param height Height of the drawing.
 * @param share Whether they are shares, which read best by quarters.
 */
export function ticksIn(height: number, share: boolean): number {
  const count = Math.max(2, Math.min(6, Math.floor(height / 45)))
  return share ? Math.min(4, count) : count
}

/**
 * Scale of the figures. It starts at 0 under bars, filled areas and radars, since their length tells the
 * figure, unless the axis is logarithmic, which has no 0. It holds the fixed lines that its bounds let in.
 *
 * @param layers Figures placed.
 * @param setting Settings.
 * @param positions Lowest and highest positions.
 * @param count Number of values to round the bounds for.
 */
export function scaleYAxis(
  layers: readonly Layer[],
  { spec, options }: Setting,
  positions: readonly [number, number],
  count: number,
): NumberScale {
  const settings = options.axes.y
  const path = 'options.axes.y'
  if (spec.stack === 'share') return shares(scaleNumbers([0, 100], settings, positions, 0, path))
  const log = settings.scale === 'log'
  const drawn = layers.flatMap(({ top }) => boundsOf(log ? positive(top) : top) ?? [])
  const filled = startsAtZero(spec) || hasArea(options.line.area, spec.stack !== undefined)
  const zero = settings.fromZero || filled
  const [low, high] = [given(settings.min) ?? -Infinity, given(settings.max) ?? Infinity]
  const fixed = valuesOfReferences({ options })
    .filter((value) => value >= low && value <= high)
    .filter((value) => !log || value > 0)
  const reached = boundsOf([...(zero && !log ? [0] : []), ...drawn, ...fixed])
  const under = log && startsAtZero(spec) && reached !== null
  const bounds = under ? ([powerUnder(reached[0]), reached[1]] as const) : reached
  return scaleNumbers(bounds, settings, positions, count, path)
}

/**
 * The power of ten under a figure, never the figure itself: the smallest bar must be seen.
 *
 * @param figure Figure above 0.
 */
function powerUnder(figure: number): number {
  return 10 ** (Math.ceil(Math.log10(figure) - 1e-9) - 1)
}

/**
 * Writes the shares by quarters, when the bounds are those of a whole.
 *
 * @param scale Scale of the shares.
 */
function shares(scale: NumberScale): NumberScale {
  return {
    at: scale.at,
    valueAt: scale.valueAt,
    ticks: (count) => {
      const [low, high] = [0, 100].map((share) => scale.ticks(count).includes(share))
      return low && high && count > 2 ? [0, 25, 50, 75, 100] : scale.ticks(count)
    },
  }
}

/**
 * The figures that a logarithmic axis can show.
 *
 * @param figures Figures.
 */
export function* positive(figures: readonly (number | null)[]): Generator<number> {
  for (const figure of figures) if (figure !== null && figure > 0) yield figure
}

/**
 * Lines and values of the axis of the figures. Bars keep the line from which they
 * start: 0, or the lowest value of a logarithmic axis.
 *
 * @param scale Scale of the figures.
 * @param ticks Values written.
 * @param frame Room of the figures.
 * @param write Writes a value.
 * @param setting Settings and colors.
 */
export function drawYAxis(
  scale: NumberScale,
  ticks: readonly number[],
  frame: Frame,
  write: (value: number) => string,
  { spec, options, theme }: Setting,
): Shape[] {
  const start = startOfBars(ticks, options.axes.y.scale)
  return ticks.flatMap((value): Shape[] => {
    const y = scale.at(value)
    const line: Shape = {
      name: 'line',
      attributes: { x1: frame.left, x2: frame.right, y1: y, y2: y, stroke: theme.axis },
    }
    const label = textAt(frame.left - GAP, y + FONT_SIZE / 3, write(value), theme.muted, 'end')
    return [...(options.axes.y.grid || (hasBars(spec) && value === start) ? [line] : []), label]
  })
}

/**
 * The value from which the bars start.
 *
 * @param ticks Values written along the axis.
 * @param scale Kind of the axis.
 */
export function startOfBars(ticks: readonly number[], scale: 'linear' | 'log'): number {
  return scale === 'log' ? Math.min(...ticks) : 0
}
