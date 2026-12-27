/**
 * Cells of a heatmap: their forms, drawn in one path per tone, so that thousands of them stay
 * light.
 */

import type { HeatmapOptions } from '../../contracts/options'
import type { Shape } from '../shapes'
import type { Tone } from './tones'

/**
 * A cell: a figure, its place, and its room.
 */
export interface Cell {
  /**
   * Places of its value of X and of its series in the model.
   */
  place: number
  series: number

  /**
   * Its column and its row, for the keyboard.
   */
  column: number
  row: number
  left: number
  top: number
  width: number
  height: number

  /**
   * `null` without data.
   */
  value: number | null
}

const round = (value: number) => Math.round(value * 100) / 100

/**
 * Trace of a cell.
 *
 * @param cell Its room.
 * @param shape Its form.
 * @param radius Radius of the corners of a square.
 */
export function traceCell(
  { left, top, width, height }: Pick<Cell, 'left' | 'top' | 'width' | 'height'>,
  shape: NonNullable<HeatmapOptions['shape']>,
  radius: number,
): string {
  const [x, y, w, h] = [left, top, width, height].map(round) as [number, number, number, number]
  const [cx, cy] = [round(x + w / 2), round(y + h / 2)]
  if (shape === 'circle') {
    const r = round(Math.min(w, h) / 2)
    return `M${round(cx - r)},${cy}a${r},${r} 0 1 1 ${2 * r},0a${r},${r} 0 1 1 ${-2 * r},0Z`
  }
  if (shape === 'diamond') {
    const r = Math.min(w, h) / 2
    return `M${cx},${round(cy - r)}L${round(cx + r)},${cy}L${cx},${round(cy + r)}L${round(cx - r)},${cy}Z`
  }
  if (shape === 'hexagon') {
    // Its points go beyond its row, between those of the next one.
    const [far, near] = [round(h * (2 / 3)), round(h / 3)]
    return `M${cx},${round(cy - far)}L${round(x + w)},${round(cy - near)}V${round(cy + near)}L${cx},${round(cy + far)}L${x},${round(cy + near)}V${round(cy - near)}Z`
  }
  // Small cells stay squares.
  const r = round(Math.min(radius, w / 4, h / 4))
  if (r === 0) return `M${x},${y}h${w}v${h}h${-w}Z`
  const corner = (dx: number, dy: number) => `a${r},${r} 0 0 1 ${dx},${dy}`
  const [across, down] = [round(w - 2 * r), round(h - 2 * r)]
  return `M${round(x + r)},${y}h${across}${corner(r, r)}v${down}${corner(-r, r)}h${-across}${corner(-r, -r)}v${-down}${corner(r, -r)}Z`
}

/**
 * Draws cells, those of one tone in one path.
 *
 * @param cells Cells.
 * @param toneOf Tone of a cell.
 * @param shape Form of the cells.
 * @param radius Radius of the corners of a square.
 */
export function drawCells(
  cells: readonly Cell[],
  toneOf: (cell: Cell) => Tone,
  shape: NonNullable<HeatmapOptions['shape']>,
  radius: number,
): Shape[] {
  const traces = new Map<string, { tone: Tone; parts: string[] }>()
  for (const cell of cells) {
    const tone = toneOf(cell)
    const key = `${tone.color} ${tone.opacity}`
    const own = traces.get(key) ?? { tone, parts: [] }
    own.parts.push(traceCell(cell, shape, radius))
    traces.set(key, own)
  }
  return [...traces.values()].map(({ tone, parts }) => ({
    name: 'path',
    attributes: { d: parts.join(''), fill: tone.color, 'fill-opacity': tone.opacity },
  }))
}
