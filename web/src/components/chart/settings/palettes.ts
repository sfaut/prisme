/**
 * Palettes offered: those of the user, those of Prisme, the known ones, and the colors that tell a
 * state.
 */

import { KNOWN_PALETTES, ABSCISSE_PALETTES, type Shades } from 'abscisse/palette'

import type { ChartPalette } from '@/api/generated/ChartPalette'
import { i18n } from '@/i18n'

const t = i18n.global.t

/**
 * Most colors in a palette, without their shades: the server checks the same.
 */
export const MOST_COLORS = 12

/**
 * Longest name of a palette, in characters: the server checks the same.
 */
export const LONGEST_NAME = 50

/**
 * Palettes of one origin.
 */
export interface PaletteGroup {
  id: 'own' | 'prisme' | 'known'
  label: string
  palettes: { id: string; name: string; colors: Shades[] }[]
}

/**
 * Names of the palettes of Prisme.
 */
const NAMES: Record<string, () => string> = {
  vive: () => t('chart.palette.vive'),
  sober: () => t('chart.palette.sober'),
  contrast: () => t('chart.palette.contrast'),
}

/**
 * Every palette, by origin; that of the user is left out while empty.
 *
 * @param own Palettes of the user.
 */
export function paletteGroups(own: readonly ChartPalette[]): PaletteGroup[] {
  const groups: PaletteGroup[] = [
    { id: 'own', label: t('chart.palette.own'), palettes: [...own] },
    {
      id: 'prisme',
      label: t('chart.palette.prisme'),
      palettes: ABSCISSE_PALETTES.map((palette) => ({
        ...palette,
        name: NAMES[palette.id]?.() ?? palette.id,
      })),
    },
    { id: 'known', label: t('chart.palette.known'), palettes: [...KNOWN_PALETTES] },
  ]
  return groups.filter(({ palettes }) => palettes.length > 0)
}

/**
 * Colors of a palette, each with its shades. One that no longer exists gives the default palette.
 *
 * @param id Identifier of the palette.
 * @param own Palettes of the user.
 */
export function shadesOfPalette(id: string, own: readonly ChartPalette[]): readonly Shades[] {
  const every = [...own, ...ABSCISSE_PALETTES, ...KNOWN_PALETTES]
  return (every.find((palette) => palette.id === id) ?? ABSCISSE_PALETTES[0]!).colors
}
