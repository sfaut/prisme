import { describe, expect, it } from 'vitest'

import { type DragPanel, type DragStart, dragSizes, shareSizes } from '../splitLayout'

/**
 * A panel of 300 pixels, at least 201, folded in 24.
 */
const panel = (size: number, min = 201, folded: number | null = 24): DragPanel => ({
  size,
  min,
  folded,
  isFolded: false,
})

const start = (overrides: Partial<DragStart> = {}): DragStart => ({
  target: panel(300),
  fillRoom: 100,
  fill: null,
  ...overrides,
})

describe('dragSizes', () => {
  it('follows the move exactly, without rounding', () => {
    expect(dragSizes(start(), 31)).toEqual({ size: 331, folded: false, fillFolded: false })
    // A move of a pixel of a screen at 125 %, 0.8 pixel of CSS.
    expect(dragSizes(start(), 0.8).size).toBeCloseTo(300.8)
  })

  it('stops when the panel that fills is at its smallest size', () => {
    expect(dragSizes(start(), 200).size).toBe(400)
  })

  it('stops at the smallest size, then folds past half the way', () => {
    // Half the way between 201 and 24: 112.5.
    expect(dragSizes(start(), -150)).toEqual({ size: 201, folded: false, fillFolded: false })
    expect(dragSizes(start(), -200)).toEqual({ size: null, folded: true, fillFolded: false })
  })

  it('unfolds past half the way, at its smallest size', () => {
    const folded = start({ target: { ...panel(24), isFolded: true }, fillRoom: 300 })
    expect(dragSizes(folded, 80)).toEqual({ size: null, folded: true, fillFolded: false })
    expect(dragSizes(folded, 100)).toEqual({ size: 201, folded: false, fillFolded: false })
  })

  it('stays folded without room for its smallest size', () => {
    const folded = start({ target: { ...panel(24), isFolded: true }, fillRoom: 50 })
    expect(dragSizes(folded, 200)).toEqual({ size: null, folded: true, fillFolded: false })
  })

  it('never jumps from a size under its smallest one', () => {
    // Shown at 150, under its smallest size of 201: half the way to 24 is 87.
    const shrunk = start({ target: panel(150) })
    expect(dragSizes(shrunk, 1)).toEqual({ size: 151, folded: false, fillFolded: false })
    expect(dragSizes(shrunk, -50)).toEqual({ size: 150, folded: false, fillFolded: false })
    expect(dragSizes(shrunk, -70)).toEqual({ size: null, folded: true, fillFolded: false })
    // Without room to grow, it stays open at the size it shows.
    expect(dragSizes(start({ target: panel(150), fillRoom: 0 }), 30).size).toBe(150)
  })

  it('folds the panel that fills past half the way below its smallest size', () => {
    // The panel that fills: 301, at least 201, folded in 0; half the way: 100.5.
    const pushed = start({ fill: panel(301, 201, 0) })
    expect(dragSizes(pushed, 100)).toEqual({ size: 400, folded: false, fillFolded: false })
    expect(dragSizes(pushed, 190)).toEqual({ size: 400, folded: false, fillFolded: false })
    // It gives then all its room: the 100 beyond its smallest size, and the 201.
    expect(dragSizes(pushed, 201)).toEqual({ size: 601, folded: false, fillFolded: true })
  })

  it('leaves the panel that fills open when it does not fold', () => {
    const pushed = start({ fill: panel(301, 201, null) })
    expect(dragSizes(pushed, 1000)).toEqual({ size: 400, folded: false, fillFolded: false })
  })
})

describe('shareSizes', () => {
  it('takes the room in proportion to the sizes', () => {
    expect(shareSizes([panel(600, 100), panel(300, 100)], 90)).toEqual([540, 270])
  })

  it('gives the room back in proportion to the sizes', () => {
    expect(shareSizes([panel(600, 100), panel(300, 100)], -90)).toEqual([660, 330])
  })

  it('stops a panel at its smallest size, the others taking the rest', () => {
    // 300 taken: 200 and 100 in proportion, but the second stops at 150.
    const sizes = shareSizes([panel(600, 100), panel(300, 250)], 300)
    expect(sizes).toEqual([350, 250])
  })

  it('keeps a panel under its smallest size at the size it shows', () => {
    expect(shareSizes([panel(600, 100), panel(150, 201)], 75)).toEqual([525, 150])
  })

  it('stops all the panels at their smallest sizes', () => {
    expect(shareSizes([panel(600, 100), panel(300, 250)], 2000)).toEqual([100, 250])
  })
})
