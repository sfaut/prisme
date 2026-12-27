/**
 * The pixels of the screen, on screens at 100, 125 and 150%.
 */

import { describe, expect, it } from 'vitest'

import { gridOf } from '../src/scene/grid'

describe('grid of the screen', () => {
  it.each([1, 1.25, 1.5])('gives whole pixels at a scale of %f', (scale) => {
    const { near, down, line } = gridOf(1 / scale)
    for (const value of [near(112.47), down(41.48), down(0.2), line(1), line(2)]) {
      expect(value * scale).toBeCloseTo(Math.round(value * scale), 6)
      expect(value).toBeGreaterThan(0)
    }
  })
})
