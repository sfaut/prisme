/**
 * Palettes: known colors measured, shades told apart, and palettes at random from a seed.
 */

import { describe, expect, it } from 'vitest'

import { DEFAULT_COLORS } from '../src/index'
import {
  fromLch,
  colorsOf,
  contrast,
  distance,
  KNOWN_PALETTES,
  toLch,
  measurePalette,
  ABSCISSE_PALETTES,
  randomPalette,
  shadesOf,
  suggestColor,
} from '../src/palette'

const ALL = [...ABSCISSE_PALETTES, ...KNOWN_PALETTES]

describe('colors', () => {
  it('go to lightness, chroma and hue, and back', () => {
    for (const color of ['#217bf4', '#000000', '#ffffff', '#de3a46', '#7f7f7f']) {
      expect(fromLch(toLch(color))).toBe(color)
    }
  })

  it('have the contrast of WCAG 2', () => {
    expect(contrast('#ffffff', '#000000')).toBeCloseTo(21)
    expect(contrast('#777777', '#ffffff')).toBeCloseTo(4.48, 1)
  })

  it('stay within what a screen shows', () => {
    expect(fromLch({ lightness: 0.7, chroma: 0.5, hue: 150 })).toMatch(/^#[\da-f]{6}$/)
  })
})

describe('palettes', () => {
  it('start with that of the charts by default', () => {
    expect(colorsOf(ABSCISSE_PALETTES[0]?.colors ?? [])).toEqual(DEFAULT_COLORS)
  })

  it('have each its own name, and valid colors', () => {
    expect(new Set(ALL.map(({ id }) => id)).size).toBe(ALL.length)
    for (const { colors } of ALL) {
      for (const color of colors.flat()) expect(color).toMatch(/^#[\da-f]{6}$/)
    }
  })

  it('give shades far from their color', () => {
    for (const [color, light, dark] of ABSCISSE_PALETTES.flatMap(({ colors }) => colors)) {
      expect(distance(color, light)).toBeGreaterThan(16)
      expect(distance(color, dark)).toBeGreaterThan(16)
    }
  })

  it('are measured', () => {
    const { weakLight, weakDark, closest, mixed } = measurePalette(['#ffff00', '#111111'])
    expect(weakLight).toEqual(['#ffff00'])
    expect(weakDark).toEqual(['#111111'])
    expect(closest).toBeGreaterThan(50)
    expect(mixed).toEqual([])
    expect(measurePalette(['#de3a46']).closest).toBeNull()
    expect(measurePalette(['#059a46', '#be6600']).mixed).toHaveLength(1)
  })

  it('receive a color far from the others', () => {
    const colors = ['#217bf4', '#de3a46']
    const added = suggestColor(colors)
    for (const color of colors) expect(distance(color, added)).toBeGreaterThan(20)
    expect(suggestColor([])).toMatch(/^#/)
  })
})

describe('palettes at random', () => {
  it('are the same for a seed, others for another', () => {
    expect(randomPalette(42)).toEqual(randomPalette('42'))
    expect(randomPalette(42)).not.toEqual(randomPalette(43))
    expect(randomPalette('prism', 3)).toHaveLength(3)
  })

  it('keep their colors apart, and readable on both backgrounds', () => {
    for (let seed = 0; seed < 50; seed += 1) {
      const colors = randomPalette(seed).map(([color]) => color)
      const { closest, light, dark } = measurePalette(colors)
      expect(closest).toBeGreaterThan(7)
      expect(Math.min(light, dark)).toBeGreaterThan(2.5)
    }
  })

  it('give the shades of each color', () => {
    const [first = ['', '', '']] = randomPalette(1)
    expect(first).toEqual(shadesOf(first[0]))
  })
})
