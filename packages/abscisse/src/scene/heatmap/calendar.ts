/**
 * Cells of a heatmap as in a calendar: a column per week, a row per day of the week, from Monday,
 * a block per year.
 */

import { dateOf, dayOf, readInstant } from '../../dates/instant'
import { readName } from '../../dates/names'
import { weekdayOf } from '../../dates/intervals'
import { ChartError } from '../../messages'
import { gridOf } from '../grid'
import type { Model } from '../model'
import type { Box } from '../room'
import { GAP, type Setting } from '../setting'
import { FONT_SIZE, type Shape, textAt } from '../shapes'
import type { Cell } from './cells'
import type { PlacedCells } from './grid'

/**
 * Largest side of a day, and between two blocks.
 */
const LARGEST = 30
const APART = 14

/**
 * Places the days.
 *
 * @param model Figures.
 * @param room Room.
 * @param setting Settings and texts.
 * @throws ChartError When X does not hold days.
 */
export function placeCalendar(model: Model, room: Box, setting: Setting): PlacedCells {
  const { options, theme, measure, format, spec, pixel } = setting
  const { field = '' } = spec.x ?? {}
  const days = model.x.map((value) => {
    const named = typeof value === 'string' ? readName(value) : null
    if (named === null || named.unit !== 'day') throw new ChartError('heatmap-calendar-days')
    return (readInstant(value as string) as { day: number }).day
  })
  const years = [...new Set(days.map((day) => dateOf(day).year))]
  const mondayOf = (day: number) => day - weekdayOf(day) + 1
  const several = years.length > 1
  const blocks = years.map((year) => {
    const own = [...days.keys()].filter((place) => dateOf(days[place] as number).year === year)
    const [first, last] = [days[own[0] as number] as number, days[own.at(-1) as number] as number]
    // Several years start in January, so that a column is the same week in each one.
    const start = mondayOf(several ? dayOf(year, 1, 1) : first)
    return { year, own, start, first, last, weeks: Math.floor((last - start) / 7) + 1 }
  })
  const weekdays = [1, 2, 3, 4, 5, 6, 7].map((day) => format(day, field, 'label', 'day-of-week'))
  const titles = years.map((year) => format(String(year), field, 'label'))
  const beside = Math.ceil(Math.max(...weekdays.map(measure))) + GAP
  const yearly = several ? Math.ceil(Math.max(...titles.map(measure))) + GAP : 0
  const left = room.left + beside + yearly
  const head = FONT_SIZE + 6
  const grid = gridOf(pixel)
  const weeks = Math.max(...blocks.map(({ weeks: own }) => own))
  const high = (room.bottom - room.top - (blocks.length - 1) * APART) / blocks.length - head
  const rough = Math.min((room.right - left) / weeks, high / 7, LARGEST)
  const step = rough >= 3 ? grid.down(rough) : Math.max(0.5, rough)
  const gap = Math.min(options.heatmap.gap === 0 ? 0 : grid.line(options.heatmap.gap), step / 3)
  const [values, empty] = [model.series[0]?.values ?? [], model.series[0]?.empty ?? []]
  const height = blocks.length * (head + 7 * step) + (blocks.length - 1) * APART
  let top = grid.near(room.top + Math.max(0, room.bottom - room.top - height) / 2)
  const start = grid.near(left)
  const cells: Cell[] = []
  const texts: Shape[] = []
  blocks.forEach((block, index) => {
    const under = top + head
    for (const place of block.own) {
      const day = days[place] as number
      const [column, row] = [Math.floor((day - block.start) / 7), weekdayOf(day) - 1]
      cells.push({
        place,
        series: 0,
        column,
        row: index * 7 + row,
        left: start + column * step + gap / 2,
        top: under + row * step + gap / 2,
        width: step - gap,
        height: step - gap,
        value: empty[place] === true ? null : (values[place] ?? null),
      })
    }
    // Every day of the week when it has room, else one in two.
    const every = step >= FONT_SIZE ? 1 : step >= FONT_SIZE / 2 ? 2 : 7
    weekdays.forEach((name, row) => {
      if (row % every !== 0) return
      const y = under + (row + 0.5) * step + FONT_SIZE / 3
      texts.push(textAt(start - GAP, y, name, theme.muted, 'end'))
    })
    if (several) {
      const y = under + 3.5 * step + FONT_SIZE / 3
      const title = textAt(room.left, y, titles[index] ?? '', theme.text)
      texts.push({ ...title, attributes: { ...title.attributes, 'font-weight': 600 } })
    }
    let free = -Infinity
    for (let month = dateOf(block.first).month; month <= dateOf(block.last).month; month += 1) {
      const first = Math.max(block.first, dayOf(block.year, month, 1))
      // The week that holds the first day of the month.
      const x = start + Math.floor((first - block.start) / 7) * step
      const name = `${block.year}-${String(month).padStart(2, '0')}`
      const text = format(name, field, 'tick')
      if (x < free || x + measure(text) > room.right) continue
      texts.push(textAt(x, under - 6, text, theme.muted))
      free = x + measure(text) + 6
    }
    top = grid.near(under + 7 * step + APART)
  })
  return { cells, texts }
}
