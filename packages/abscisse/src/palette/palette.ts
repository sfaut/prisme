/**
 * Palettes: the shades of a color, what a palette is worth for the eye, a color to add, and
 * palettes at random from a seed.
 */

import { colorBlindDistance, fromLch, contrast, distance, toLch } from './color'

/**
 * A color, then its lighter shade and its darker one.
 */
export type Shades = [color: string, light: string, dark: string]

/**
 * Backgrounds on which a palette is measured, light then dark.
 */
export const BACKGROUNDS = { light: '#ffffff', dark: '#18181b' } as const

/**
 * Least contrast of a mark with its background (WCAG 2, 1.4.11), and least distance under which a
 * color-blind reader mixes two colors.
 */
export const MIN_CONTRAST = 3
export const MIN_DISTANCE = 6

/**
 * What a palette is worth.
 */
export interface PaletteMeasure {
  /**
   * Least contrast with each background.
   */
  light: number
  dark: number

  /**
   * Colors under the least contrast, on each background.
   */
  weakLight: string[]
  weakDark: string[]

  /**
   * Distance between the two closest colors, `null` for a single one.
   */
  closest: number | null

  /**
   * Pairs that a color-blind reader mixes, the closest first.
   */
  mixed: [string, string][]
}

/**
 * Gives a color its two shades, far enough from it not to be taken for it.
 *
 * @param color Color, `#rrggbb`.
 */
export function shadesOf(color: string): Shades {
  const { lightness, chroma, hue } = toLch(color)
  const high = lightness > 0.74 ? Math.min(0.93, lightness + 0.1) : Math.min(0.86, lightness + 0.17)
  return [
    color,
    fromLch({ lightness: high, chroma: chroma * 0.6, hue }),
    fromLch({ lightness: Math.max(0.28, lightness - 0.17), chroma: chroma * 0.95, hue }),
  ]
}

/**
 * Colors of a palette in the order they are given to the series: every color, then the lighter
 * shades, then the darker ones.
 *
 * @param palette Colors with their shades.
 */
export function colorsOf(palette: readonly Shades[]): string[] {
  return ([0, 1, 2] as const).flatMap((shade) => palette.map((shades) => shades[shade]))
}

/**
 * Measures a palette: contrasts, closest colors, pairs mixed by a color-blind reader.
 *
 * @param colors Colors, without their shades.
 */
export function measurePalette(colors: readonly string[]): PaletteMeasure {
  const pairs = colors.flatMap((a, index) =>
    colors.slice(index + 1).map((b): [string, string] => [a, b]),
  )
  const under = (background: string) =>
    colors.filter((color) => contrast(color, background) < MIN_CONTRAST)
  const least = (background: string) =>
    Math.min(21, ...colors.map((color) => contrast(color, background)))
  return {
    light: least(BACKGROUNDS.light),
    dark: least(BACKGROUNDS.dark),
    weakLight: under(BACKGROUNDS.light),
    weakDark: under(BACKGROUNDS.dark),
    closest: pairs.length === 0 ? null : Math.min(...pairs.map(([a, b]) => distance(a, b))),
    mixed: pairs
      .filter(([a, b]) => colorBlindDistance(a, b) < MIN_DISTANCE)
      .toSorted((one, other) => colorBlindDistance(...one) - colorBlindDistance(...other)),
  }
}

/**
 * Finds a color to add to a palette, the farthest from those it has.
 *
 * @param colors Colors already there.
 */
export function suggestColor(colors: readonly string[]): string {
  const hues = Array.from({ length: 30 }, (_, index) => index * 12)
  return farthest(
    hues.flatMap((hue) => [0.6, 0.7].map((lightness) => fromLch({ lightness, chroma: 0.16, hue }))),
    colors,
  )
}

/**
 * Makes a palette at random: the same seed gives the same one. Each color is the farthest from the
 * others among those drawn, so that they can be told apart.
 *
 * @param seed Seed, a number or a text.
 * @param count Number of colors. Default: 8.
 */
export function randomPalette(seed: number | string, count = 8): Shades[] {
  const next = randomFrom(String(seed))
  const draw = () =>
    fromLch({ lightness: 0.56 + 0.13 * next(), chroma: 0.1 + 0.09 * next(), hue: 360 * next() })
  const colors: string[] = []
  while (colors.length < count) {
    const drawn = Array.from({ length: 48 }, draw)
    colors.push(colors.length === 0 ? (drawn[0] as string) : farthest(drawn, colors))
  }
  return colors.map(shadesOf)
}

/**
 * The color farthest from others, for every reader.
 *
 * @param candidates Colors to choose from.
 * @param colors Colors to keep away from.
 */
function farthest(candidates: readonly string[], colors: readonly string[]): string {
  let [best = '#217bf4'] = candidates
  let most = -1
  for (const candidate of candidates) {
    const away = Math.min(
      ...colors.map(
        (color) => distance(candidate, color) + colorBlindDistance(candidate, color) / 2,
      ),
    )
    if (away > most) [best, most] = [candidate, away]
  }
  return best
}

/**
 * Numbers at random from 0 to 1, always the same for a seed: mulberry32 over a hash of the seed.
 *
 * @param seed Seed.
 */
function randomFrom(seed: string): () => number {
  let state = 2166136261
  for (const character of seed) state = Math.imul(state ^ (character.codePointAt(0) ?? 0), 16777619)
  return () => {
    state = (state + 0x6d2b79f5) | 0
    let value = Math.imul(state ^ (state >>> 15), 1 | state)
    value = (value + Math.imul(value ^ (value >>> 7), 61 | value)) ^ value
    return ((value ^ (value >>> 14)) >>> 0) / 4294967296
  }
}
