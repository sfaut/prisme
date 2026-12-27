/**
 * Colors of a heatmap: a figure gives a color and its strength, from light to full. The strength is
 * an opacity over the background, so that light and dark pages each have their own light end.
 */

import type { Setting } from '../setting'

/**
 * Strength of the lowest figure: 0 would not be told from an empty cell.
 */
const LEAST = 0.12

/**
 * Number of strengths, when they follow the figures: more would not be told apart.
 */
const FINE = 64

/**
 * A color and its strength.
 */
export interface Tone {
  color: string
  opacity: number
}

/**
 * Colors of the figures.
 */
export interface Tones {
  low: number
  high: number

  /**
   * Whether two colors part the figures.
   */
  double: boolean
  toneOf(value: number): Tone
}

/**
 * Chooses the colors of figures.
 *
 * @param values Figures.
 * @param setting Settings.
 */
export function tonesOf(values: readonly number[], { options }: Setting): Tones {
  const { scale, middle, color, under, steps, min, max } = options.heat
  const [least, most] = values.reduce(
    ([a, b], value) => [Math.min(a, value), Math.max(b, value)],
    [Infinity, -Infinity],
  )
  const low = min ?? least
  const high = Math.max(low, max ?? most)
  const double = scale === 'two' || (scale === 'auto' && low < middle && high > middle)
  const first = color || (options.colors[0] ?? 'currentColor')
  const second = under || farthest(first, options.colors)
  const count = steps || FINE
  const far = Math.max(Math.abs(high - middle), Math.abs(low - middle))
  return {
    low,
    high,
    double,
    toneOf(value) {
      const held = Math.max(low, Math.min(high, value))
      const share = double
        ? far === 0
          ? 0
          : Math.abs(held - middle) / far
        : high === low
          ? 1
          : (held - low) / (high - low)
      // Each step covers as much of the figures, its last one included.
      const step = Math.min(count - 1, Math.floor(share * count + 1e-9))
      const strength = count === 1 ? 1 : step / (count - 1)
      return {
        color: double && held < middle ? second : first,
        opacity: LEAST + (1 - LEAST) * strength,
      }
    },
  }
}

/**
 * Hue of a hexadecimal color, in degrees, `null` for a gray or another form.
 *
 * @param color Color.
 */
function hueOf(color: string): number | null {
  const parts = /^#([\da-f]{2})([\da-f]{2})([\da-f]{2})/i.exec(color)
  if (parts === null) return null
  const [red = 0, green = 0, blue = 0] = parts.slice(1).map((one) => parseInt(one, 16))
  const [most, least] = [Math.max(red, green, blue), Math.min(red, green, blue)]
  if (most - least < 24) return null
  const turn =
    most === red
      ? (green - blue) / (most - least)
      : most === green
        ? 2 + (blue - red) / (most - least)
        : 4 + (red - green) / (most - least)
  return (turn * 60 + 360) % 360
}

/**
 * The color of a palette whose hue is the farthest from another one, among its first eight.
 *
 * @param from Color.
 * @param palette Palette.
 */
function farthest(from: string, palette: readonly string[]): string {
  const hue = hueOf(from)
  const others = palette.slice(0, 8).filter((color) => color !== from)
  if (hue === null) return others[0] ?? from
  const away = (color: string) => {
    const own = hueOf(color)
    if (own === null) return -1
    const turn = Math.abs(own - hue) % 360
    return Math.min(turn, 360 - turn)
  }
  return others.reduce((a, b) => (away(b) > away(a) ? b : a), others[0] ?? from)
}
