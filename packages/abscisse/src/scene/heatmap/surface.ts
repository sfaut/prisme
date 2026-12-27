/**
 * Reading of a heatmap: a cell, and its figure on the strip of the colors. The arrows go from one
 * cell to the next, in the four directions.
 */

import type { HeatmapOptions } from '../../contracts/options'
import { textOfX } from '../kinds'
import type { Model } from '../model'
import type { Setting } from '../setting'
import type { Scene } from '../shapes'
import { type Cell, traceCell } from './cells'
import type { Strip } from './strip'
import type { Tones } from './tones'

/**
 * A heatmap drawn.
 */
interface Drawn {
  cells: readonly Cell[]
  model: Model
  tones: Tones
  strip: Strip
  shape: NonNullable<HeatmapOptions['shape']>
}

/**
 * Makes a heatmap readable.
 *
 * @param drawn What is drawn.
 * @param setting Settings and texts.
 */
export function heatmapSurface(
  { cells, model, tones, strip, shape }: Drawn,
  setting: Setting,
): NonNullable<Scene['own']> {
  const { spec, options, theme, format, describe } = setting
  const { field = '', label = field } = spec.y[0] ?? {}
  const places = [...cells.keys()]
  const known = new Map(cells.map(({ column, row }, place) => [`${column} ${row}`, place]))
  const half = options.heatmap.gap / 2 + 0.5
  const find = (x: number, y: number) => {
    const place = cells.findIndex(
      ({ left, top, width, height }) =>
        x >= left - half && x < left + width + half && y >= top - half && y < top + height + half,
    )
    return place < 0 ? null : { place, series: -1 }
  }
  const nameOf = (series: number) => model.series[series]?.name ?? ''
  return {
    pick(place) {
      const cell = cells[place]
      const x = model.x[cell?.place ?? 0] ?? null
      return spec.series === undefined ? { x } : { x, series: nameOf(cell?.series ?? 0) }
    },
    surface: {
      orientation: 'horizontal',
      places,
      find,
      pick: find,
      beside({ place }) {
        const { left = 0, top = 0, width = 0, height = 0 } = cells[place] ?? {}
        const box = { left, right: left + width, top, bottom: top + height }
        return { x: left + width / 2, y: top + height / 2, box }
      },
      move(key, reading) {
        const steps: Record<string, readonly [number, number]> = {
          ArrowLeft: [-1, 0],
          ArrowRight: [1, 0],
          ArrowUp: [0, -1],
          ArrowDown: [0, 1],
        }
        if (key === 'Home') return { place: 0, series: -1 }
        if (key === 'End') return { place: places.length - 1, series: -1 }
        const step = steps[key]
        if (step === undefined) return null
        const cell = cells[reading?.place ?? -1]
        if (reading === null || cell === undefined) return { place: 0, series: -1 }
        const next = known.get(`${cell.column + step[0]} ${cell.row + step[1]}`)
        return { place: next ?? reading.place, series: -1 }
      },
      content({ place }) {
        const cell = cells[place]
        if (cell === undefined) return { title: '', rows: [], total: null, more: 0 }
        const { value, series } = cell
        const title = textOfX(model, cell.place, (one) =>
          format(one, spec.x?.field ?? '', 'tooltip'),
        )
        const row = {
          name: spec.series === undefined ? label : nameOf(series),
          value:
            value === null
              ? describe({ code: 'heatmap-no-data', values: {} })
              : format(value, field, 'tooltip'),
          color: value === null ? '' : tones.toneOf(value).color,
          share: '',
          pointed: false,
        }
        return { title, rows: [row], total: null, more: 0 }
      },
      guides({ place }) {
        const cell = cells[place]
        if (cell === undefined) return { under: [], over: [] }
        const d = traceCell(cell, shape, options.heatmap.cornerRadius)
        const veil = { d, fill: theme.text, 'fill-opacity': 0.18 }
        const marks = cell.value === null ? [] : strip.mark(cell.value)
        return { under: [], over: [{ name: 'path', attributes: veil }, ...marks] }
      },
    },
  }
}
