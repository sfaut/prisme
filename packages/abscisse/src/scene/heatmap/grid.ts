/**
 * Cells of a heatmap in rows and columns: a column per value of X, a row per series.
 */

import { parentOf } from '../../dates/names'
import { gridOf } from '../grid'
import { textOfX, writerOf } from '../kinds'
import type { CompleteOptions } from '../../settings/schema'
import type { Model } from '../model'
import type { Box } from '../room'
import { GAP, type Setting } from '../setting'
import { FONT_SIZE, type Shape, textAt } from '../shapes'
import { cut } from '../texts'
import type { Cell } from './cells'

/**
 * Largest share of the width that the names of the rows take.
 */
const WIDEST = 0.28

/**
 * Between two names of columns.
 */
const APART = 10

/**
 * Distance of the rows of regular hexagons, as a share of that of their columns.
 */
const REGULAR = Math.sqrt(3) / 2

/**
 * Cells placed, and what is written around them.
 */
export interface PlacedCells {
  cells: Cell[]
  texts: Shape[]
}

/**
 * Places the cells.
 *
 * @param model Figures.
 * @param room Room.
 * @param setting Settings and texts.
 */
export function placeGrid(model: Model, room: Box, setting: Setting): PlacedCells {
  const { options, theme, measure, format, spec, pixel } = setting
  const { gap: asked, shape } = options.heatmap
  const [columns, rows] = [model.x.length, model.series.length]
  const { field = '' } = spec.x ?? {}
  const names = model.series.map(({ label }) =>
    cut(label, (room.right - room.left) * WIDEST, measure),
  )
  const beside = Math.ceil(Math.max(0, ...names.map(measure))) + GAP
  const dated = model.placing.kind === 'dates'
  const texts = model.x.map((_, place) =>
    textOfX(model, place, writerOf(format, spec.x, dated ? 'tick' : 'label')),
  )
  const above = model.x.map((value) => (dated && typeof value === 'string' ? parentOf(value) : ''))
  const tiered = above.some((name) => name !== '')
  const foot = FONT_SIZE + 8 + (tiered ? FONT_SIZE + 4 : 0)
  const hexagon = shape === 'hexagon'
  const grid = gridOf(pixel)
  const roomX =
    Math.max(1, room.right - room.left - beside) / (columns + (hexagon && rows > 1 ? 0.5 : 0))
  // A honeycomb goes beyond its first and last rows.
  const roomY = Math.max(1, room.bottom - foot - room.top) / (rows + (hexagon ? 1 / 3 : 0))
  const [wide, high] = fit(roomX, roomY, options.heatmap)
  const [stepX, stepY] = [wide, high].map((size) => (size >= 3 ? grid.down(size) : size)) as [
    number,
    number,
  ]
  const gap = Math.min(asked === 0 ? 0 : grid.line(asked), stepX / 3, stepY / 3)
  const spare = (roomY - stepY) * (rows + (hexagon ? 1 / 3 : 0))
  const top = grid.near(room.top + spare / 2 + (hexagon ? stepY / 6 : 0))
  // The names and their rows stand together in the middle.
  const free = (roomX - stepX) * (columns + (hexagon && rows > 1 ? 0.5 : 0))
  const start = grid.near(room.left + beside + free / 2)
  const cells = model.series.flatMap(({ values, empty }, row) =>
    values.map((value, place): Cell => {
      const shift = hexagon && row % 2 === 1 ? stepX / 2 : 0
      return {
        place,
        series: row,
        column: place,
        row,
        left: start + place * stepX + shift + gap / 2,
        top: top + row * stepY + gap / 2,
        width: stepX - gap,
        height: stepY - gap,
        value: empty[place] === true ? null : value,
      }
    }),
  )
  const base = top + rows * stepY + (hexagon ? stepY / 6 : 0) + FONT_SIZE + 4
  const middle = (place: number) =>
    start + (place + 0.5) * stepX + (hexagon && rows > 1 ? stepX / 4 : 0)
  const width = Math.max(0, ...texts.map(measure))
  // One name in two, in three... when they do not fit; a long one is cut before.
  const every = dated || columns * (width + APART) <= columns * stepX ? stepFor(width, stepX) : 1
  const fits = dated ? Infinity : Math.max(stepX - APART / 2, 0)
  const shown = !dated && every === 1 && fits < 24 ? stepFor(Math.min(width, 60), stepX) : every
  const labels = texts.flatMap((text, place): Shape[] => {
    if (place % shown !== 0) return []
    const limit = shown > 1 ? shown * stepX - APART : fits
    const written = cut(text, limit, measure)
    const half = measure(written) / 2
    const at = Math.max(room.left + half, Math.min(room.right - half, middle(place)))
    return [textAt(at, base, written, theme.muted, 'middle')]
  })
  const tiers: Shape[] = []
  let from = 0
  above.forEach((name, place) => {
    if (above[place + 1] === name) return
    if (name !== '') {
      const text = format(name, field, 'tier')
      const size = (place + 1 - from) * stepX
      if (measure(text) + 4 <= size) {
        const at = (middle(from) + middle(place)) / 2
        tiers.push(textAt(at, base + FONT_SIZE + 4, text, theme.muted, 'middle'))
      }
    }
    from = place + 1
  })
  const rowNames = names.map((name, row) =>
    textAt(start - GAP, top + (row + 0.5) * stepY + FONT_SIZE / 3, name, theme.text, 'end'),
  )
  // Rows too thin for their names keep one in two, in three...
  const lines = Math.max(1, Math.ceil((FONT_SIZE + 1) / stepY))
  return { cells, texts: [...rowNames.filter((_, row) => row % lines === 0), ...labels, ...tiers] }
}

/**
 * Distances of the cells: as wide as high, unless they are stretched over the room.
 *
 * @param wide Width that a column can take.
 * @param high Height that a row can take.
 * @param heat Settings.
 */
function fit(
  wide: number,
  high: number,
  { shape, stretched }: CompleteOptions['heatmap'],
): [number, number] {
  if (stretched) return [wide, high]
  const ratio = shape === 'hexagon' ? REGULAR : 1
  const side = Math.min(wide, high / ratio)
  return [side, side * ratio]
}

/**
 * How many columns a name takes.
 *
 * @param width Width of the name.
 * @param step Width of a column.
 */
function stepFor(width: number, step: number): number {
  return Math.max(1, Math.ceil((width + APART) / step))
}
