/**
 * Entry `abscisse/palette`: palettes and measures of colors, apart from the drawing. A chart
 * receives its colors by `options.colors`: this is what an application makes them with.
 */

export { blindDistance, colorOf, contrast, distance, type Lch, lchOf } from './palette/color'
export { type KnownPalette, KNOWN_PALETTES, OWN_PALETTES } from './palette/known'
export {
  BACKGROUNDS,
  colorsOf,
  LEAST_CONTRAST,
  LEAST_DISTANCE,
  measurePalette,
  type PaletteMeasure,
  randomPalette,
  type Shades,
  shadesOf,
  suggestColor,
} from './palette/palette'
export { inkOn } from './scene/ink'
