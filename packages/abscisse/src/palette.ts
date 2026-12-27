/**
 * Entry `abscisse/palette`: palettes and measures of colors, apart from the drawing. A chart
 * receives its colors by `options.colors`: this is what an application makes them with.
 */

export { colorBlindDistance, fromLch, contrast, distance, type Lch, toLch } from './palette/color'
export { type KnownPalette, KNOWN_PALETTES, ABSCISSE_PALETTES } from './palette/known'
export {
  BACKGROUNDS,
  colorsOf,
  MIN_CONTRAST,
  MIN_DISTANCE,
  measurePalette,
  type PaletteMeasure,
  randomPalette,
  type Shades,
  shadesOf,
  suggestColor,
} from './palette/palette'
export { textColorOn } from './scene/ink'
