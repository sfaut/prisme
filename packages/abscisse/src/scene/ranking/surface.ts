/**
 * Reading of a ranking: a step or a line of the podium; along the periods, the line of a series
 * passes over the others.
 */

import { boxSurface } from '../boxes'
import type { Guides } from '../guides'
import type { Reading } from '../reading'
import type { Setting } from '../setting'
import type { Plot, Shape } from '../shapes'
import type { Surface } from '../surface'
import type { BumpLine } from './bump'
import type { PlacedStanding } from './podium'

/**
 * How much of the other series the veil hides.
 */
const VEIL = 0.7

/**
 * Makes a podium readable: the arrows go down the ranks.
 *
 * @param podium What is drawn.
 * @param setting Settings and texts.
 */
export function podiumSurface(podium: readonly PlacedStanding[], setting: Setting): Surface {
  // The steps are drawn from the left, the first one in the middle.
  const order = [...podium.keys()].toSorted(
    (a, b) => (podium[a]?.rank ?? 0) - (podium[b]?.rank ?? 0) || a - b,
  )
  const { spec, format, describe } = setting
  const { field = '', label = field } = spec.y[0] ?? {}
  const row = (name: string, value: string, color = '') => ({
    name,
    value,
    color,
    share: '',
    pointed: false,
  })
  const behind = describe({ code: 'ranking-difference', values: {} })
  return boxSurface(
    podium,
    order,
    (one) => ({
      title: `${one.rank}. ${one.name}`,
      rows: [
        row(label, format(one.value, field, 'tooltip'), one.color),
        ...(one.gap === '' ? [] : [row(behind, one.gap)]),
      ],
      total: null,
      more: 0,
    }),
    setting,
  )
}

/**
 * Draws the period read, and the series pointed over the others, which a veil makes lighter.
 *
 * @param lines Series drawn.
 * @param plot Where they stand.
 * @param reading What is read.
 * @param setting Settings and colors.
 */
export function bumpGuides(
  lines: readonly BumpLine[],
  { positions, frame }: Plot,
  { place, series }: Reading,
  { options, theme, size }: Setting,
): Guides {
  const at = positions[place] ?? 0
  const { line: kind } = options.guides.x
  const guide = {
    x1: at,
    x2: at,
    y1: frame.top,
    y2: frame.bottom,
    stroke: theme.muted,
    'stroke-dasharray': kind === 'dashed' ? '4 4' : 'none',
  }
  const { line = [], discs = [], names = [] } = lines[series] ?? {}
  // Under the periods, which stay as they are, and over the names at both ends.
  const veil: Shape = {
    name: 'rect',
    attributes: {
      x: 0,
      y: frame.top - 1,
      width: size.width,
      height: frame.bottom - frame.top + 2,
      fill: theme.surface,
      'fill-opacity': VEIL,
    },
  }
  const faded = options.ranking.faded && discs.length > 0
  // An edge of the background first: the line passes over those it crosses.
  const thicker = (more: number, change = {}): Shape[] =>
    line.map(({ attributes, ...shape }) => ({
      ...shape,
      attributes: {
        ...attributes,
        'stroke-width': (attributes['stroke-width'] as number) + more,
        ...change,
      },
    }))
  return {
    under: kind === 'none' ? [] : [{ name: 'line', attributes: guide }],
    over: [
      ...(faded ? [veil, ...names] : []),
      ...thicker(6, { stroke: theme.surface }),
      ...thicker(2),
      ...discs,
    ],
  }
}
