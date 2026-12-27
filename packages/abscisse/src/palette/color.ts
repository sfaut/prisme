/**
 * Colors as the eye sees them: OKLab, whose distances follow what is perceived
 * (https://bottosson.github.io/posts/oklab/), and the contrast of WCAG 2. Distances are given
 * times 100: under 5 to 10, two colors are hard to tell apart side by side.
 */

/**
 * Red, green and blue, linear, from 0 to 1.
 */
type Rgb = readonly [number, number, number]

/**
 * Lightness, and the two axes of the color.
 */
type Lab = readonly [number, number, number]

/**
 * A color by its lightness (0 to 1), its chroma (0 to about 0.3) and its hue (degrees).
 */
export interface Lch {
  lightness: number
  chroma: number
  hue: number
}

/**
 * What a reader without red cones, and one without green cones, see: matrices on linear RGB of
 * Machado, Oliveira and Fernandes, 2009, whole severity
 * (https://www.inf.ufrgs.br/~oliveira/pubs_files/CVD_Simulation/CVD_Simulation.html).
 */
const BLIND: readonly (readonly [Rgb, Rgb, Rgb])[] = [
  [
    [0.152286, 1.052583, -0.204868],
    [0.114503, 0.786281, 0.099216],
    [-0.003882, -0.048116, 1.051998],
  ],
  [
    [0.367322, 0.860646, -0.227968],
    [0.280085, 0.672501, 0.047413],
    [-0.01182, 0.04294, 0.968881],
  ],
]

/**
 * Reads a color, `#rrggbb`; black for anything else.
 *
 * @param color Color.
 */
function read(color: string): Rgb {
  const [, red = '0', green = '0', blue = '0'] =
    /^#([\da-f]{2})([\da-f]{2})([\da-f]{2})$/i.exec(color) ?? []
  const linear = (digits: string) => {
    const part = parseInt(digits, 16) / 255
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4
  }
  return [linear(red), linear(green), linear(blue)]
}

/**
 * Writes a color, `#rrggbb`, its parts brought back between 0 and 1.
 *
 * @param rgb Color.
 */
function write(rgb: Rgb): string {
  const digits = rgb.map((part) => {
    const own = Math.min(1, Math.max(0, part))
    const curved = own <= 0.0031308 ? 12.92 * own : 1.055 * own ** (1 / 2.4) - 0.055
    return Math.round(curved * 255)
      .toString(16)
      .padStart(2, '0')
  })
  return `#${digits.join('')}`
}

/**
 * Turns a color into OKLab.
 *
 * @param rgb Color.
 */
function toLab([red, green, blue]: Rgb): Lab {
  const l = Math.cbrt(0.4122214708 * red + 0.5363325363 * green + 0.0514459929 * blue)
  const m = Math.cbrt(0.2119034982 * red + 0.6806995451 * green + 0.1073969566 * blue)
  const s = Math.cbrt(0.0883024619 * red + 0.2817188376 * green + 0.6299787005 * blue)
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ]
}

/**
 * Turns a color by its lightness, chroma and hue into RGB, which may be out of what a screen shows.
 *
 * @param color Color.
 */
function toRgb({ lightness, chroma, hue }: Lch): Rgb {
  const angle = (hue * Math.PI) / 180
  const [a, b] = [chroma * Math.cos(angle), chroma * Math.sin(angle)]
  const l = (lightness + 0.3963377774 * a + 0.2158037573 * b) ** 3
  const m = (lightness - 0.1055613458 * a - 0.0638541728 * b) ** 3
  const s = (lightness - 0.0894841775 * a - 1.291485548 * b) ** 3
  return [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ]
}

/**
 * Lightness, chroma and hue of a color.
 *
 * @param color Color, `#rrggbb`.
 */
export function toLch(color: string): Lch {
  const [lightness, a, b] = toLab(read(color))
  const hue = ((Math.atan2(b, a) * 180) / Math.PI + 360) % 360
  return { lightness, chroma: Math.hypot(a, b), hue }
}

/**
 * Writes a color by its lightness, chroma and hue. The chroma is lowered until a screen can show
 * it: the lightness and the hue are kept.
 *
 * @param color Color.
 */
export function fromLch({ lightness, chroma, hue }: Lch): string {
  let own = chroma
  const isShown = () =>
    toRgb({ lightness, chroma: own, hue }).every((part) => part > -0.0005 && part < 1.0005)
  while (own > 0 && !isShown()) own -= 0.002
  return write(toRgb({ lightness, chroma: Math.max(0, own), hue }))
}

/**
 * Distance between two colors.
 *
 * @param a Color.
 * @param b Color.
 */
export function distance(a: string, b: string): number {
  return between(toLab(read(a)), toLab(read(b)))
}

/**
 * Distance between two colors for a color-blind reader, the least of the two common forms.
 *
 * @param a Color.
 * @param b Color.
 */
export function colorBlindDistance(a: string, b: string): number {
  const [one, other] = [read(a), read(b)]
  const distances = BLIND.map((matrix) => {
    const see = (color: Rgb): Lab => {
      const [red, green, blue] = matrix.map((row) => {
        const part = row[0] * color[0] + row[1] * color[1] + row[2] * color[2]
        return Math.min(1, Math.max(0, part))
      })
      return toLab([red ?? 0, green ?? 0, blue ?? 0])
    }
    return between(see(one), see(other))
  })
  return Math.min(...distances)
}

/**
 * Distance between two colors in OKLab.
 *
 * @param a Color.
 * @param b Color.
 */
function between(a: Lab, b: Lab): number {
  return 100 * Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2])
}

/**
 * Contrast between two colors, from 1 to 21 (WCAG 2).
 *
 * @param a Color.
 * @param b Color.
 */
export function contrast(a: string, b: string): number {
  const [light = 0, dark = 0] = [a, b]
    .map((color) => {
      const [red, green, blue] = read(color)
      return 0.2126 * red + 0.7152 * green + 0.0722 * blue
    })
    .toSorted((one, other) => other - one)
  return (light + 0.05) / (dark + 0.05)
}
