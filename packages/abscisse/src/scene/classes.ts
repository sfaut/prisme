/**
 * Classes of a histogram along the axis of X: each bar goes from the lower bound of its class to
 * the upper one, and the bounds are written under the edges of the bars.
 */

import { given } from '../settings/words'
import type { Bin } from '../contracts/data'
import type { Bins } from '../contracts/spec'
import type { CompleteOptions } from '../settings/schema'
import type { Along } from './along'
import { boundsOf, scaleNumbers, withBounds } from './axes'
import { positive } from './ordinate'

/**
 * Places the classes between two positions, the first and the last edges on them.
 *
 * @param classes Classes, in order.
 * @param settings Settings of the axis of X.
 * @param bins Classes asked, whose bounds are always written.
 * @param range First and last positions.
 */
export function placeClasses(
  classes: readonly Bin[],
  settings: CompleteOptions['axes']['x'],
  bins: Bins | undefined,
  range: readonly [number, number],
): Along {
  const edges = [...new Set(classes.flatMap(({ from, to }) => [from, to]))].toSorted(
    (a, b) => a - b,
  )
  const log = settings.scale === 'log'
  const drawn = log ? positive(edges) : edges
  const scale = scaleNumbers(boundsOf(drawn), settings, range, 0, 'options.axes.x')
  const sides = classes.map(({ from, to }): [number, number] => [scale.at(from), scale.at(to)])
  const [low, high] = [given(settings.min), given(settings.max)]
  const inside = (edge: number) =>
    edge >= (low ?? -Infinity) && edge <= (high ?? Infinity) && (!log || edge > 0)
  const shown = edges.filter(inside)
  const bound = (asked: number | null, own: number | undefined) =>
    asked ?? (own !== undefined && shown.includes(own) ? own : null)
  const bounds = [bound(low, bins?.min), bound(high, bins?.max)] as const
  return {
    positions: sides.map(([from, to]) => (from + to) / 2),
    // The last class may be narrower.
    slot: Math.max(0, ...sides.slice(0, 2).map(([from, to]) => to - from || 0)),
    sides: sides.map(([from, to]) => [Math.max(from, range[0]), Math.min(to, range[1])]),
    scale: {
      ...scale,
      ticks: (count) => withBounds(edgesToWrite(shown, count), bounds, scale.at),
    },
  }
}

/**
 * Edges to write: all of them, or one in two, in five, in ten and so on, those that are the
 * roundest.
 *
 * @param edges Edges, in order.
 * @param count Most edges to write.
 */
function edgesToWrite(edges: readonly number[], count: number): number[] {
  const [first = 0, second = first + 1] = edges
  const width = second - first
  // The number of an edge counts from 0 when the classes start at multiples of their width.
  const start = Math.abs(first / width - Math.round(first / width)) < 1e-6 ? first / width : 0
  for (let power = 1; ; power *= 10) {
    for (const digit of [1, 2, 5]) {
      const every = digit * power
      const kept = edges.filter((_, index) => Math.round(start + index) % every === 0)
      if (kept.length <= count) return kept.length === 0 ? [first] : kept
    }
  }
}
