/**
 * What a drawing gives to read its figures back, once they are placed.
 */

import type { Along } from './along'
import type { Frame, NumberScale } from './axes'
import type { Model } from './model'
import type { Plot } from './shapes'
import type { Layer } from './stack'

/**
 * Prepares the reading of a drawing.
 *
 * @param input Figures placed.
 */
export function plotOf(input: {
  model: Model
  layers: readonly Layer[]
  frame: Frame
  along: Along
  scale: NumberScale
  lying: boolean
  stacked: boolean
}): Plot {
  const { model, layers, frame, along, scale, lying, stacked } = input
  return {
    model,
    frame,
    lying,
    stacked,
    positions: along.positions,
    slot: along.slot,
    heightOf(series, place) {
      const top = layers[series]?.top[place] ?? null
      const height = top === null ? NaN : scale.at(top)
      return Number.isFinite(height) ? height : null
    },
    valueAt: scale.valueAt,
  }
}
