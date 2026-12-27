/**
 * Reading of a pie: the slice under the pointer or under its label, or the center of a slice
 * zoomed on. With the keyboard, the arrows go around a ring, outward and inward.
 */

import type { Box } from '../room'
import type { Setting } from '../setting'
import type { Surface, TooltipContent } from '../surface'
import { polarOf, type Sector } from './inside'
import { drawSector } from './layout'
import { sliceNameOf, shareOf } from './names'
import type { Focus, Slice } from './slices'
import { type Key, type Node, OTHERS, type PieModel } from './tree'

/**
 * Place of the center, where a slice has its own.
 */
const CENTER = -1

/**
 * A pie drawn, for what follows the pointer.
 */
export interface PieDrawing {
  model: PieModel
  focus: Focus
  slices: readonly Slice[]

  /**
   * Place of each slice, and of its label outside.
   */
  sectors: readonly Sector[]
  labels: readonly (Box | undefined)[]

  /**
   * Radius of the hole.
   */
  hole: number
}

/**
 * What a click does.
 */
export interface Chosen {
  /**
   * Values of the slice, level by level, `null` when it is none of the data.
   */
  values: Node['key'][] | null

  /**
   * Way to the slice to zoom on, `null` to stay.
   */
  zoom: Key[] | null
}

/**
 * Tells what choosing a place of a pie does: a slice made of others opens, the center goes back.
 *
 * @param pie Drawing.
 * @param place Place chosen.
 */
export function choose({ focus, slices }: PieDrawing, place: number): Chosen {
  if (place === CENTER) return { values: null, zoom: keysOf(focus.path).slice(0, -1) }
  const slice = slices[place]
  if (slice === undefined) return { values: null, zoom: null }
  const keys = keysOf(slice.path)
  return {
    values: slice.node.key === OTHERS ? null : keys.filter((key) => key !== OTHERS),
    zoom: slice.opens ? keys : null,
  }
}

/**
 * Keys of a way to a slice.
 *
 * @param path Slices, from the first level.
 */
const keysOf = (path: readonly Node[]): Key[] => path.map(({ key }) => key)

/**
 * Makes a pie readable.
 *
 * @param pie Drawing.
 * @param setting Settings and texts.
 */
export function pieSurface(pie: PieDrawing, setting: Setting): Surface {
  const { focus, slices, sectors, labels, hole } = pie
  const zoomed = focus.path.length > 0
  const at = (place: number) => ({ place, series: -1 })

  /**
   * The place under a position, `null` out of the pie.
   *
   * @param x Position.
   * @param y Position.
   */
  function find(x: number, y: number) {
    const [first] = sectors
    if (first === undefined) return null
    const { angle, distance } = polarOf(x - first.x, y - first.y)
    if (distance < hole) return zoomed ? at(CENTER) : null
    const place = sectors.findIndex(
      ({ inner, outer, start, end }) =>
        distance >= inner && distance <= outer && angle >= start && angle <= end,
    )
    if (place >= 0) return at(place)
    const named = labels.findIndex(
      (box) =>
        box !== undefined && x >= box.left && x <= box.right && y >= box.top && y <= box.bottom,
    )
    return named >= 0 ? at(named) : null
  }

  return {
    orientation: 'horizontal',
    places: [...(zoomed ? [CENTER] : []), ...slices.keys()],
    find,
    pick: find,
    beside({ place }) {
      const sector = sectors[place] ?? sectors[0]
      if (sector === undefined) return { x: 0, y: 0 }
      if (place === CENTER) return { x: sector.x, y: sector.y }
      const [middle, away] = [(sector.start + sector.end) / 2, (sector.inner + sector.outer) / 2]
      return { x: sector.x + Math.sin(middle) * away, y: sector.y - Math.cos(middle) * away }
    },
    move(key, reading) {
      const place = reading?.place ?? null
      const slice = place === null ? undefined : slices[place]
      if (!['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End'].includes(key)) {
        return null
      }
      if (place === null || slice === undefined) {
        // From the center, or from nothing read yet, a key enters the first ring.
        if (place === CENTER && key === 'ArrowUp') return at(CENTER)
        return at(key === 'End' ? slices.findLastIndex(({ ring }) => ring === 0) : 0)
      }
      const ring = [...slices.keys()].filter((one) => slices[one]?.ring === slice.ring)
      const index = ring.indexOf(place)
      const child = slices.findIndex(({ parent }) => parent === place)
      const inward = slice.parent < 0 && !zoomed ? place : slice.parent
      const next: Record<string, number | undefined> = {
        ArrowLeft: ring.at(index - 1),
        ArrowRight: ring[(index + 1) % ring.length],
        ArrowUp: inward,
        ArrowDown: child < 0 ? place : child,
        Home: ring[0],
        End: ring.at(-1),
      }
      return at(next[key] ?? place)
    },
    content: ({ place }) => tellPlace(pie, place, setting),
    guides({ place }) {
      const sector = sectors[place]
      if (sector === undefined) return { under: [], over: [] }
      // The veil of the band of the bars: the slice read stands out, without an outline.
      const veil = drawSector(sector, {
        fill: setting.theme.text,
        'fill-opacity': 0.08,
        'pointer-events': 'none',
      })
      return { under: [], over: [veil] }
    },
  }
}

/**
 * Writes what the tooltip says of a slice: its figure, then its shares of its parent, of the whole
 * circle, which its label tells, and of the total.
 *
 * @param pie Drawing.
 * @param place Slice, or the center.
 * @param setting Settings and texts.
 */
function tellPlace(
  { model, focus, slices }: PieDrawing,
  place: number,
  setting: Setting,
): TooltipContent {
  const { options, format, describe } = setting
  const slice = slices[place]
  const path = slice?.path ?? focus.path
  const node = path.at(-1) ?? model.root
  // Once each, and never the slice itself.
  const wholes = new Set([path.at(-2), focus.path.at(-1)].filter((one) => one !== node))
  const { name, field } = model.measure
  const { value: total } = model.root
  const row = { color: '', pointed: false, share: '' }
  const color =
    slice === undefined
      ? ''
      : slice.opacity === 1
        ? slice.color
        : `color-mix(in srgb, ${slice.color} ${slice.opacity * 100}%, ${setting.theme.surface})`
  const written = (value: number) => format(value, field, 'tooltip')
  const of = (code: string, whole: number, values = {}) => ({
    ...row,
    name: describe({ code, values }),
    value: shareOf(node.value, whole, setting),
  })
  return {
    title: path.map((one) => sliceNameOf(one, setting)).join(' › '),
    rows: [
      { ...row, name, color, value: written(node.value) },
      ...[...wholes].flatMap((one) =>
        one === undefined ? [] : [of('share-of', one.value, { name: sliceNameOf(one, setting) })],
      ),
      of('share-of-total', total),
    ],
    total: options.tooltip.total
      ? { name: describe({ code: 'total', values: {} }), value: written(total), share: '' }
      : null,
    more: 0,
  }
}
