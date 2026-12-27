/**
 * Reading of a ranking: a step or a line of the podium; along the periods, the line of a series
 * passes over the others.
 */

import type { Guides } from '../guides'
import type { Reading } from '../reading'
import type { Setting } from '../setting'
import type { Plot, Shape } from '../shapes'
import type { Surface } from '../surface'
import type { BumpLine } from './bump'
import type { Placed } from './podium'

/**
 * Makes a podium readable: the arrows go down the ranks.
 *
 * @param podium What is drawn.
 * @param setting Settings and texts.
 */
export function podiumSurface(podium: readonly Placed[], setting: Setting): Surface {
  // The steps are drawn from the left, the first one in the middle.
  const order = [...podium.keys()].toSorted(
    (a, b) => (podium[a]?.rank ?? 0) - (podium[b]?.rank ?? 0) || a - b,
  )
  const find = (x: number, y: number): Reading | null => {
    const place = podium.findIndex(
      ({ box }) => x >= box.left && x <= box.right && y >= box.top && y < box.bottom,
    )
    return place < 0 ? null : { place, series: -1 }
  }
  return {
    orientation: 'vertical',
    places: order,
    find,
    pick: find,
    beside({ place }) {
      const { left = 0, right = 0, top = 0, bottom = 0 } = podium[place]?.box ?? {}
      return { x: (left + right) / 2, y: (top + bottom) / 2 }
    },
    move(key, reading) {
      const index = reading === null ? -1 : order.indexOf(reading.place)
      const moves: Record<string, number> = {
        ArrowUp: index - 1,
        ArrowLeft: index - 1,
        ArrowDown: index + 1,
        ArrowRight: index + 1,
        Home: 0,
        End: order.length - 1,
      }
      const next = moves[key]
      if (next === undefined) return null
      return { place: order[Math.max(0, Math.min(order.length - 1, next))] ?? 0, series: -1 }
    },
    tell({ place }) {
      const one = podium[place]
      if (one === undefined) return { title: '', rows: [], total: null, more: 0 }
      const { spec, format, describe } = setting
      const { field = '', label = field } = spec.y[0] ?? {}
      const row = (name: string, value: string, color = '') => ({
        name,
        value,
        color,
        share: '',
        pointed: false,
      })
      const behind = describe({ code: 'gap-with-first', values: {} })
      return {
        title: `${one.rank}. ${one.name}`,
        rows: [
          row(label, format(one.value, field, 'tooltip'), one.color),
          ...(one.gap === '' ? [] : [row(behind, one.gap)]),
        ],
        total: null,
        more: 0,
      }
    },
    guides({ place }) {
      const box = podium[place]?.box
      if (box === undefined) return { under: [], over: [] }
      const { left, right, top, bottom } = box
      const room = { x: left, y: top, width: right - left, height: bottom - top, rx: 4 }
      const veil: Shape = {
        name: 'rect',
        attributes: { ...room, fill: setting.theme.text, 'fill-opacity': 0.08 },
      }
      return { under: [veil], over: [] }
    },
  }
}

/**
 * Draws the period read, and the series pointed over the others.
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
  { options, theme }: Setting,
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
  const { line = [], discs = [] } = lines[series] ?? {}
  // An edge of the background first: the line passes over those it crosses.
  const thicker = (more: number, change = {}) =>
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
    over: [...thicker(6, { stroke: theme.surface }), ...thicker(2), ...discs],
  }
}
