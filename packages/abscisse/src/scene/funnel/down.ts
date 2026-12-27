/**
 * A funnel whose steps go down: a line per step, its name on the left, its figure and its share of
 * the first one on the right.
 */

import { GAP } from '../setting'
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
 * Largest share of the width that the names take.
 */
const WIDEST = 0.28

/**
 * Largest height of a bar.
 */
const HIGHEST = 72

/**
 * Draws the steps one under the other.
 *
 * @param input Steps, room and texts.
 */
export function drawDown({ steps, room, setting, texts }: FunnelInput): FunnelDrawing {
  const { options, theme, measure } = setting
  const width = room.right - room.left
  const widest = (list: readonly string[]) => Math.ceil(Math.max(0, ...list.map(measure)))
  const names = steps.map(({ name }) => cut(name, width * WIDEST, measure))
  const partWidth = widest(texts.map(({ part }) => part))
  const left = room.left + widest(names) + 2 * GAP
  const figureEnd = room.right - (partWidth === 0 ? 0 : partWidth + 2 * GAP)
  const right = Math.max(left + 1, figureEnd - widest(texts.map(({ figure }) => figure)) - 2 * GAP)
  const middle = (left + right) / 2

  const count = steps.length
  const slot = (room.bottom - room.top) / Math.max(1, count)
  const gap = count < 2 ? 0 : Math.min(STEP_GAP, slot * SHARE)
  const height = Math.max(1, Math.min(HIGHEST, slot - gap))
  const pitch = height + gap
  const start = room.top + Math.max(0, room.bottom - room.top - pitch * count + gap) / 2
  const highest = Math.max(...steps.map(({ value }) => value))
  const lengthOf = (value: number) => (highest > 0 ? ((right - left) * value) / highest : 0)
  // Too many steps for their texts: one in two, in three... keeps its own.
  const every = Math.max(1, Math.ceil(TEXT_HEIGHT / pitch))

  const placed = steps.map((step, index): Step => {
    const [top, half] = [start + index * pitch, lengthOf(step.value) / 2]
    const bottom = top + height
    return {
      ...step,
      box: { left: room.left, right: room.right, top: top - gap / 2, bottom: bottom + gap / 2 },
      mark: { left: middle - half, right: middle + half, top, bottom },
    }
  })
  const shapes = placed.flatMap(({ mark, color }, index): Shape[] => {
    const { figure = '', part = '' } = texts[index] ?? {}
    const next = placed[index + 1]?.mark
    const rate = texts[index + 1]?.rate ?? ''
    const base = (mark.top + mark.bottom) / 2 + FONT_SIZE / 3
    const length = mark.right - mark.left
    const rx = Math.min(options.funnel.cornerRadius, height / 2, length / 2)
    const bar = { x: mark.left, y: mark.top, width: length, height, rx, fill: color }
    return [
      ...(next === undefined || !options.funnel.joined
        ? []
        : [
            {
              name: 'path' as const,
              attributes: {
                d: `M${mark.left},${mark.bottom}H${mark.right}L${next.right},${next.top}H${next.left}Z`,
                fill: color,
                ...JOINT,
              },
            },
          ]),
      { name: 'rect', attributes: bar },
      ...(index % every === 0
        ? [
            textAt(room.left, base, names[index] ?? '', theme.text),
            textAt(figureEnd, base, figure, theme.text, 'end'),
            ...(part === '' ? [] : [textAt(room.right, base, part, theme.muted, 'end')]),
          ]
        : []),
      ...(rate === '' || gap < TEXT_HEIGHT
        ? []
        : [textAt(middle, mark.bottom + gap / 2 + FONT_SIZE / 3, rate, theme.text, 'middle')]),
    ]
  })
  return { shapes, placed }
}
