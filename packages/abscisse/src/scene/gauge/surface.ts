/**
 * Reading of a gauge: a ring, its figure and its targets. The arrows go from one ring to the next.
 */

import { polar, traceArc } from '../arc'
import type { Row } from '../reading'
import type { Setting } from '../setting'
import type { Scene } from '../shapes'
import { listMoves } from '../boxes'
import type { Dial } from './layout'

/**
 * Makes a gauge readable.
 *
 * @param dial Rings drawn.
 * @param setting Settings and texts.
 */
export function gaugeSurface(dial: Dial, setting: Setting): NonNullable<Scene['own']> {
  const { center, from, sweep, rings } = dial
  const { theme, format, describe, options, spec } = setting
  const places = [...rings.keys()]
  const measure = spec.y[0]?.label ?? spec.y[0]?.field ?? ''
  const find = (x: number, y: number) => {
    const [across, down] = [x - center.x, y - center.y]
    const away = Math.hypot(across, down)
    const last = rings.at(-1)
    // The middle belongs to the only ring.
    if (rings.length === 1 && away <= (rings[0]?.outer ?? 0)) return { place: 0, series: -1 }
    const angle = (Math.atan2(across, -down) * 180) / Math.PI
    const turned = (((angle - from) % 360) + 360) % 360
    if (turned > sweep || last === undefined || away < last.inner) return null
    const place = rings.findIndex(({ inner, outer }) => away <= outer + 2 && away >= inner - 2)
    return place < 0 ? null : { place, series: -1 }
  }
  const row = (name: string, value: string, color = ''): Row => ({
    name,
    value,
    color,
    share: '',
    pointed: false,
  })
  return {
    pick: (place) => ({ x: rings[place]?.x ?? null }),
    surface: {
      orientation: 'vertical',
      places,
      find,
      pick: find,
      beside({ place }) {
        const { inner = 0, outer = 0 } = rings[place] ?? {}
        return polar(center, (inner + outer) / 2, from + sweep / 2)
      },
      move: listMoves(places),
      content({ place }) {
        const ring = rings[place]
        if (ring === undefined) return { title: '', rows: [], total: null, more: 0 }
        const { label: name, value, field, color } = ring
        const text = value === null ? '–' : format(value, field, 'tooltip')
        const { zones, targets } = options.gauge
        const zone = zones.findLast(
          ({ from: low, to, label }) =>
            label !== '' && value !== null && value >= low && value <= to,
        )
        return {
          title: name,
          rows: [
            row(zone?.label || (spec.x === undefined ? name : measure), text, color),
            ...targets.map(({ at, label, color: own }) =>
              row(
                label || describe({ code: 'gauge-target', values: {} }),
                format(at, field, 'tooltip'),
                own === 'auto' ? undefined : own,
              ),
            ),
          ],
          total: null,
          more: 0,
        }
      },
      guides({ place }) {
        const ring = rings[place]
        if (ring === undefined || rings.length === 1) return { under: [], over: [] }
        const { inner, outer } = ring
        const veil = {
          d: traceArc(center, (inner + outer) / 2, from, from + sweep),
          fill: 'none',
          stroke: theme.text,
          'stroke-opacity': 0.15,
          'stroke-width': outer - inner,
        }
        return { under: [], over: [{ name: 'path', attributes: veil }] }
      },
    },
  }
}
