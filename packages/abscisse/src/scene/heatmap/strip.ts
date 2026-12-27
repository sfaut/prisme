/**
 * Legend of a heatmap: the strip of its colors between their bounds, above, under or at the right
 * of the cells, and the color of a cell without data.
 */

import { given } from '../../settings/words'
import { gridOf } from '../grid'
import type { Setting } from '../setting'
import { FONT_SIZE, type Shape, textAt } from '../shapes'
import type { Tones } from './tones'

/**
 * Thickness and length of the strip, and room around it.
 */
const THICK = 10
const LONG = 160
const NEAR = 6
const UNDER = 12

/**
 * Number of parts of a strip that follows the figures.
 */
const PARTS = 40

/**
 * A strip: the room it takes, its shapes, and where a figure stands on it.
 */
export interface Strip {
  inset: { top: number; right: number; bottom: number }
  shapes: Shape[]

  /**
   * Marks a figure on the strip.
   */
  mark(value: number): Shape[]
}

/**
 * Places the strip.
 *
 * @param tones Colors.
 * @param missing Whether some cells have no data.
 * @param bottom Bottom of the room.
 * @param setting Settings, size and texts.
 */
export function drawStrip(tones: Tones, missing: boolean, bottom: number, setting: Setting): Strip {
  const { options, size, theme, measure, format, describe, spec, above = 0, pixel } = setting
  const none = { top: 0, right: 0, bottom: 0 }
  const { place } = options.legend
  if (place === 'none' || bottom - above < 100) return { inset: none, shapes: [], mark: () => [] }
  const { field = '' } = spec.y[0] ?? {}
  const write = (value: number) => format(value, field, 'axis')
  const { low, high } = tones
  const [first, last] = [write(low), write(high)]
  const shades = given(options.heatmap.shades)
  const count = shades === null ? PARTS : shades * (tones.double ? 2 : 1)
  // Parts that end between two pixels would show as stripes.
  const partOf = (long: number) => gridOf(pixel).down(Math.max(long / count, pixel ?? 1))
  const valueAt = (share: number) => low + (high - low) * share
  const upright = place === 'right'
  const empty = describe({ code: 'heatmap-no-data', values: {} })
  const square = (x: number, y: number): Shape[] => [
    {
      name: 'rect',
      attributes: {
        x,
        y,
        width: THICK,
        height: THICK,
        rx: 2,
        fill: theme.axis,
        'fill-opacity': 0.6,
      },
    },
    textAt(x + THICK + NEAR, y + THICK - 1, empty, theme.muted),
  ]
  if (upright) {
    const wide = Math.max(measure(first), measure(last), missing ? measure(empty) : 0)
    const inset = { ...none, right: Math.ceil(wide) + THICK + NEAR + 16 }
    const x = size.width - inset.right + 16
    const height = partOf(Math.min(LONG, bottom - above - 40))
    const long = height * count
    const top = gridOf(pixel).near(above + (bottom - above - long) / 2)
    const parts = Array.from({ length: count }, (_, part): Shape => {
      const { color, opacity } = tones.toneOf(valueAt(1 - (part + 0.5) / count))
      const box = { x, y: top + part * height, width: THICK, height }
      return { name: 'rect', attributes: { ...box, fill: color, 'fill-opacity': opacity } }
    })
    return {
      inset,
      shapes: [
        ...parts,
        textAt(x + THICK + NEAR, top + FONT_SIZE * 0.8, last, theme.muted),
        textAt(x + THICK + NEAR, top + long, first, theme.muted),
        ...(missing ? square(x, top + long + 12) : []),
      ],
      mark(value) {
        const y = top + long * (1 - shareOf(value, tones))
        return [pointer(`M${x - 1},${y}l-6,-4v8Z`, theme.text)]
      },
    }
  }
  const height = THICK + UNDER + 4
  const y = place === 'top' ? above + 4 : bottom - THICK
  const x = Math.ceil(measure(first)) + NEAR
  const extra = missing ? THICK + 2 * NEAR + 16 + measure(empty) : 0
  const room = size.width - x - measure(last) - NEAR - extra
  const width = partOf(Math.max(20, Math.min(LONG, room)))
  const long = width * count
  const parts = Array.from({ length: count }, (_, part): Shape => {
    const { color, opacity } = tones.toneOf(valueAt((part + 0.5) / count))
    const box = { x: x + part * width, y, width, height: THICK }
    return { name: 'rect', attributes: { ...box, fill: color, 'fill-opacity': opacity } }
  })
  const end = x + long + NEAR
  return {
    inset: { ...none, [place]: height },
    shapes: [
      textAt(0, y + THICK - 1, first, theme.muted),
      ...parts,
      textAt(end, y + THICK - 1, last, theme.muted),
      ...(missing ? square(end + measure(last) + 16, y) : []),
    ],
    mark(value) {
      const at = x + long * shareOf(value, tones)
      return [pointer(`M${at},${y + THICK + 1}l-4,6h8Z`, theme.text)]
    },
  }
}

/**
 * Place of a figure between the bounds, from 0 to 1.
 *
 * @param value Figure.
 * @param tones Colors.
 */
function shareOf(value: number, { low, high }: Tones): number {
  return high === low ? 0.5 : Math.max(0, Math.min(1, (value - low) / (high - low)))
}

const pointer = (d: string, fill: string): Shape => ({ name: 'path', attributes: { d, fill } })
