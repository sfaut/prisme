/**
 * A palette being made: its colors in the order the series receive them, each with its two shades,
 * computed until they are changed by hand.
 */

import { type Shades, shadesOf, suggestColor } from 'abscisse/palette'

import type { ChartPalette } from '@/api/generated/ChartPalette'

import { MOST_COLORS } from './palettes'

/**
 * Shade of a color: the color itself, its lighter one, its darker one.
 */
export type Shade = 0 | 1 | 2

/**
 * Palette being made.
 */
export interface PaletteDraft {
  /**
   * Identifier of the palette changed, empty for a new one.
   */
  id: string
  name: string
  colors: Shades[]

  /**
   * Shades set by hand, which a change of their color leaves as they are.
   */
  byHand: [boolean, boolean, boolean][]

  /**
   * Color being changed: its rank, and its shade.
   */
  at: { rank: number; shade: Shade }
}

/**
 * Starts a palette from colors.
 *
 * @param name Name proposed.
 * @param colors Colors with their shades.
 */
export function draftFrom(name: string, colors: readonly Shades[]): PaletteDraft {
  return {
    id: '',
    name,
    colors: colors.slice(0, MOST_COLORS).map(([...shades]) => shades as Shades),
    byHand: colors.slice(0, MOST_COLORS).map(() => [false, false, false]),
    at: { rank: 0, shade: 0 },
  }
}

/**
 * Opens a palette of the user again: its shades that are not the computed ones were set by hand.
 *
 * @param palette Palette of the user.
 */
export function reopenDraft({ id, name, colors }: ChartPalette): PaletteDraft {
  const byHand = colors.map(([color, light, dark]): [boolean, boolean, boolean] => {
    const computed = shadesOf(color)
    return [false, light !== computed[1], dark !== computed[2]]
  })
  return { ...draftFrom(name, colors), id, byHand }
}

/**
 * Changes the color being edited. Its shades follow, except those set by hand.
 *
 * @param draft Palette being made, changed in place.
 * @param color New color, `#rrggbb`.
 */
export function paint(draft: PaletteDraft, color: string): void {
  const { rank, shade } = draft.at
  const shades = draft.colors[rank]!
  const byHand = draft.byHand[rank]!
  shades[shade] = color
  if (shade === 0) {
    compute(draft, rank)
  } else {
    byHand[shade] = true
  }
}

/**
 * Gives a color its computed shades again.
 *
 * @param draft Palette being made, changed in place.
 */
export function recompute(draft: PaletteDraft): void {
  const { rank } = draft.at
  draft.byHand[rank] = [false, false, false]
  compute(draft, rank)
}

/**
 * Computes the shades of a color that were not set by hand.
 *
 * @param draft Palette being made, changed in place.
 * @param rank Rank of the color.
 */
function compute(draft: PaletteDraft, rank: number): void {
  const shades = draft.colors[rank]!
  const computed = shadesOf(shades[0])
  for (const shade of [1, 2] as const) {
    if (!draft.byHand[rank]![shade]) {
      shades[shade] = computed[shade]
    }
  }
}

/**
 * Adds the color the most different from the others, and goes to it.
 *
 * @param draft Palette being made, changed in place.
 */
export function addColor(draft: PaletteDraft): void {
  if (draft.colors.length < MOST_COLORS) {
    draft.colors.push(shadesOf(suggestColor(draft.colors.map(([color]) => color))))
    draft.byHand.push([false, false, false])
    draft.at = { rank: draft.colors.length - 1, shade: 0 }
  }
}

/**
 * Removes the color being edited, unless it is alone.
 *
 * @param draft Palette being made, changed in place.
 */
export function removeColor(draft: PaletteDraft): void {
  const { rank } = draft.at
  if (draft.colors.length > 1) {
    draft.colors.splice(rank, 1)
    draft.byHand.splice(rank, 1)
    draft.at = { rank: Math.min(rank, draft.colors.length - 1), shade: 0 }
  }
}

/**
 * Moves a color to another rank, and goes to it.
 *
 * @param draft Palette being made, changed in place.
 * @param from Its rank.
 * @param to Its new rank, brought back within the palette.
 */
export function moveColor(draft: PaletteDraft, from: number, to: number): void {
  const rank = Math.max(0, Math.min(draft.colors.length - 1, to))
  draft.colors.splice(rank, 0, ...draft.colors.splice(from, 1))
  draft.byHand.splice(rank, 0, ...draft.byHand.splice(from, 1))
  draft.at = { rank, shade: draft.at.shade }
}
