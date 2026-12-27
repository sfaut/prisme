/**
 * What a drawing gives to read its figures back, once they are placed.
 */

import type { Along } from './along'
import type { Frame, NumberScale } from './axes'
import type { Model } from './model'
import type { Plot } from './shapes'
import type { Layer } from './stack'

/**
 * Width of each value of X, from its sides.
 *
 * @param sides Sides of each value.
 */
function widthOf(sides: NonNullable<Along['sides']>): (place: number) => number {
  return (place) => {
    const [from = 0, to = 0] = sides[place] ?? []
    return to - from
  }
}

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
  horizontal: boolean
  stacked: boolean
}): Plot {
  const { model, layers, frame, along, scale, horizontal, stacked } = input
  return {
    model,
    frame,
    horizontal,
    stacked,
    positions: along.positions,
    slot: along.slot,
    ...(along.sides === undefined ? {} : { widthAt: widthOf(along.sides) }),
    heightOf(series, place) {
      const top = layers[series]?.top[place] ?? null
      const height = top === null ? NaN : scale.at(top)
      return Number.isFinite(height) ? height : null
    },
    valueAt: scale.valueAt,
  }
}
