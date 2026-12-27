/**
 * Layout of a funnel: what is left of a quantity from one step to the next. Each step is a bar as
 * long as its figure, around one middle; between two of them, what goes from one to the other, and
 * its share. The steps go down (`down.ts`) or to the right (`across.ts`).
 */

import type { Model } from '../model'
import { drawNotes } from '../notes'
import type { Setting } from '../setting'
import type { Scene } from '../shapes'
import { drawAcross } from './across'
import { drawDown } from './down'
import { stepsOf, notesOfFunnel, textsOf } from './steps'

/**
 * Places a funnel.
 *
 * @param model Figures.
 * @param setting Settings, size and texts.
 * @throws ChartError When a figure is negative.
 */
export function layoutFunnel(model: Model, setting: Setting): Omit<Scene, 'series'> {
  const { spec, size, above = 0 } = setting
  const steps = stepsOf(model, setting)
  const notes = drawNotes(notesOfFunnel(model, steps.length, setting), setting)
  const room = {
    left: 0,
    right: size.width,
    top: above + 2,
    bottom: Math.max(above + 3, size.height - notes.height - 2),
  }
  const draw = spec.direction === 'horizontal' ? drawAcross : drawDown
  const { shapes, placed } = draw({ steps, room, setting, texts: textsOf(steps, setting) })
  return { ...size, shapes: [...shapes, ...notes.shapes], spots: [], plot: null, funnel: placed }
}
