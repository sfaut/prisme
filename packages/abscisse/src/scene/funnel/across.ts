/**
 * A funnel whose steps go to the right: a column per step, its name over the bars, its figure and
 * its share of the first one under them.
 */

import { type Shape, FONT_SIZE, textAt } from '../shapes'
import { cut } from '../texts'
import {
  STEP_GAP,
  type FunnelDrawing,
  type FunnelInput,
  JOINT,
  TEXT_HEIGHT,
  SHARE,
  type Step,
} from './steps'

/**
 * Largest width of a bar.
 */
const WIDEST = 160

/**
 * Between two texts side by side, and between a text and the bars.
 */
const APART = 8

/**
 * Draws the steps side by side.
 *
 * @param input Steps, room and texts.
 */
export function drawAcross({ steps, room, setting, texts }: FunnelInput): FunnelDrawing {
  const { options, theme, measure } = setting
  const width = room.right - room.left
  const widest = (list: readonly string[]) => Math.ceil(Math.max(0, ...list.map(measure)))
  const parts = texts.some(({ part }) => part !== '')
  const top = room.top + TEXT_HEIGHT + APART
  const bottom = Math.max(top + 1, room.bottom - (parts ? 2 : 1) * TEXT_HEIGHT - APART)
  const middle = (top + bottom) / 2

  const count = steps.length
  const slot = width / Math.max(1, count)
  const rates = widest(texts.map(({ rate }) => rate))
  const gap = count < 2 ? 0 : Math.min(Math.max(STEP_GAP, rates + APART), slot * SHARE)
  const thick = Math.max(1, Math.min(WIDEST, slot - gap))
  const pitch = thick + gap
  const start = room.left + Math.max(0, width - pitch * count + gap) / 2
  const highest = Math.max(...steps.map(({ value }) => value))
  const lengthOf = (value: number) => (highest > 0 ? ((bottom - top) * value) / highest : 0)
  // Too many steps for their figures: one in two, in three... keeps its texts.
  const written = widest(texts.flatMap(({ figure, part }) => [figure, part]))
  const every = Math.max(1, Math.ceil((written + APART) / pitch))

  /**
   * Writes a text at the middle of a column, moved at the edges of the drawing.
   */
  const write = (center: number, base: number, text: string, color: string): Shape => {
    const half = measure(text) / 2
    const at = Math.max(room.left + half, Math.min(room.right - half, center))
    return textAt(at, base, text, color, 'middle')
  }

  const placed = steps.map((step, index): Step => {
    const [left, half] = [start + index * pitch, lengthOf(step.value) / 2]
    const right = left + thick
    return {
      ...step,
      box: { left: left - gap / 2, right: right + gap / 2, top: room.top, bottom: room.bottom },
      mark: { left, right, top: middle - half, bottom: middle + half },
    }
  })
  const shapes = placed.flatMap(({ mark, color, name }, index): Shape[] => {
    const { figure = '', part = '' } = texts[index] ?? {}
    const next = placed[index + 1]?.mark
    const rate = texts[index + 1]?.rate ?? ''
    const center = (mark.left + mark.right) / 2
    const length = mark.bottom - mark.top
    const rx = Math.min(options.funnel.cornerRadius, thick / 2, length / 2)
    const bar = { x: mark.left, y: mark.top, width: thick, height: length, rx, fill: color }
    const under = bottom + APART + FONT_SIZE
    return [
      ...(next === undefined || !options.funnel.joined
        ? []
        : [
            {
              name: 'path' as const,
              attributes: {
                d: `M${mark.right},${mark.top}V${mark.bottom}L${next.left},${next.bottom}V${next.top}Z`,
                fill: color,
                ...JOINT,
              },
            },
          ]),
      { name: 'rect', attributes: bar },
      ...(index % every === 0
        ? [
            write(
              center,
              room.top + FONT_SIZE,
              cut(name, every * pitch - APART, measure),
              theme.text,
            ),
            write(center, under, figure, theme.text),
            ...(part === '' ? [] : [write(center, under + TEXT_HEIGHT, part, theme.muted)]),
          ]
        : []),
      ...(rate === '' || measure(rate) > gap
        ? []
        : [textAt(mark.right + gap / 2, middle + FONT_SIZE / 3, rate, theme.text, 'middle')]),
    ]
  })
  return { shapes, placed }
}
