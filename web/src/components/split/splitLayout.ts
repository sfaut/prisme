/**
 * Splitter of Prisme: panels side by side or one above the
 * other, laid out by the browser (flexbox) with the lengths of the theme, and
 * resized by the lines between them (`SplitGroup`, `SplitPanel`,
 * `SplitHandle`).
 *
 * A panel takes its default size (a theme variable), or the size the user gave
 * it, in CSS pixels, as the line left it: the line follows the pointer, and
 * its position is kept as it is at the end of the drag, without rounding. One panel of the group fills the room left. The browser lays the
 * group out on its own, shown or hidden: the code only computes during a drag
 * or a key on a line, from the lengths it measures then. This module holds
 * that computation, without the page.
 *
 * The room a line gives or takes goes, according to the strategy of the group
 * (`SplitStrategy`), to the panel that fills alone, or to all the open panels
 * beyond the line, in proportion to their sizes (`shareSizes`).
 *
 * A panel that folds or unfolds, and the panels that take or give its room,
 * change size in a short transition (`SplitPanel.vue`), except during the
 * drag of a line, which they follow without delay (`resizing`), and when
 * the user asks for reduced motion.
 */
import { type InjectionKey, inject } from 'vue'

/**
 * Panels side by side (`horizontal`) or one above the other (`vertical`).
 */
export type SplitDirection = 'horizontal' | 'vertical'

/**
 * Where the room a line gives or takes goes: to the panel that fills alone,
 * or, without one, to the room left free (`fill`); to all the open panels
 * beyond the line, in proportion to their sizes, each one down to its
 * smallest size (`proportional`).
 */
export type SplitStrategy = 'fill' | 'proportional'

/**
 * Panel of a group, as the lines of the group see it.
 */
export interface SplitPanelEntry {
  /**
   * Id of the panel, named by the line that resizes it (`controls`).
   */
  id: () => string
  /**
   * Element of the panel, once mounted.
   */
  element: () => HTMLElement | null
  /**
   * Does the panel fill the room left by the others?
   */
  isFill: () => boolean
  /**
   * Is the panel folded?
   */
  isFolded: () => boolean
  /**
   * Does the open panel share the room of the panel that fills, without a
   * size of its own (no default size, none kept)?
   */
  isShared: () => boolean
  /**
   * Smallest size open (CSS length), absent for none; read from the panel,
   * as a folded panel drops it from its style.
   */
  minSize: () => string | undefined
  /**
   * Folded size (CSS length), absent when the panel does not fold.
   */
  foldedSize: () => string | undefined
  /**
   * Shows a size during a drag, in CSS pixels, or the kept size again
   * (`null`).
   */
  showSize: (size: number | null) => void
  /**
   * Keeps a size, in CSS pixels.
   */
  keepSize: (size: number) => void
  /**
   * Folds or unfolds the panel.
   */
  fold: (folded: boolean) => void
}

/**
 * What a group gives to its panels and its lines.
 */
export interface SplitGroupContext {
  /**
   * Direction of the group.
   */
  direction: () => SplitDirection
  /**
   * Where the room a line gives or takes goes.
   */
  strategy: () => SplitStrategy
  /**
   * Panels of the group, in the order of the page.
   */
  panels: () => SplitPanelEntry[]
  /**
   * Adds a panel to the group.
   */
  register: (panel: SplitPanelEntry) => void
  /**
   * Removes a panel from the group.
   */
  unregister: (panel: SplitPanelEntry) => void
  /**
   * Measures a CSS length (`var(--spacing)`, `var(--side-panel-min-width)`) in pixels,
   * at the time of the call.
   */
  measure: (length: string) => number
  /**
   * Room of the group no panel or line takes, in pixels, at the time of the
   * call: what a line takes from when no panel fills the group.
   */
  freeRoom: () => number
  /**
   * Starts or ends the drag of a line: during it, the panels change size
   * without a transition (`data-resizing` on the group).
   */
  resizing: (value: boolean) => void
  /**
   * Starts or ends the folding or unfolding of a panel: until all have
   * ended, the group is marked `data-folding`, and its panels animate during
   * the drag of a line too.
   */
  folding: (panel: SplitPanelEntry, value: boolean) => void
}

/**
 * Key under which a group gives its context to its panels and its lines.
 */
export const SPLIT_GROUP: InjectionKey<SplitGroupContext> = Symbol('split-group')

/**
 * Context of the group a panel or a line stands in.
 *
 * @param component Name of the component, for the error.
 * @throws {Error} Outside of a group.
 */
export function useSplitGroup(component: string): SplitGroupContext {
  const group = inject(SPLIT_GROUP)
  if (group === undefined) {
    throw new Error(`${component} outside of a SplitGroup`)
  }
  return group
}

/**
 * Number of steps a key moves a line by: four steps, a `rem`.
 */
export const KEY_STEPS = 4

/**
 * A panel at the start of a drag, its lengths in pixels.
 */
export interface DragPanel {
  /**
   * Size shown.
   */
  size: number
  /**
   * Smallest size, open.
   */
  min: number
  /**
   * Folded size, `null` when the panel does not fold.
   */
  folded: number | null
  /**
   * Is the panel folded?
   */
  isFolded: boolean
}

/**
 * State of a group at the start of a drag, as a line sees it.
 */
export interface DragStart {
  /**
   * Panel the line resizes.
   */
  target: DragPanel
  /**
   * Room the panels beyond the line can give: the size of the panel that
   * fills beyond its smallest one (`fill`), or the sum of those of the open
   * panels beyond the line (`proportional`).
   */
  fillRoom: number
  /**
   * Panel that fills, when it folds: pushed below its smallest size, it
   * folds in turn. `null` without a panel that fills, or when it does not
   * fold.
   */
  fill: DragPanel | null
}

/**
 * Size and fold of the panel of a line after a move of the line.
 */
export interface DragResult {
  /**
   * Size, in CSS pixels, as the line left it; `null` when folded (the panel
   * keeps the size it unfolds to).
   */
  size: number | null
  /**
   * Is the panel folded?
   */
  folded: boolean
  /**
   * Has the move folded the panel that fills?
   */
  fillFolded: boolean
}

/**
 * Small gap under which two lengths in pixels are equal: the sizes measured
 * come back from the layout with fractions.
 */
const EPSILON = 1e-6

/**
 * Size of the panel of a line when the line has moved by `delta` pixels,
 * towards the room of the panel that fills (positive: the panel of the line
 * grows). The size follows the move exactly, without rounding.
 *
 * Below its smallest size, the panel folds past half the way to its folded
 * size, and stops at its smallest size before; a panel open under its
 * smallest size takes the size it shows in place of it, so that it never
 * jumps as the line starts moving. It takes its room from the
 * panel that fills, down to the smallest size of that one, and stops there;
 * a panel that fills and folds (`fill`) folds the same way, past half the
 * way below its smallest size, and gives then all its room.
 *
 * @param start State of the group at the start of the drag.
 * @param delta Move of the line, in pixels.
 */
export function dragSizes(start: DragStart, delta: number): DragResult {
  const { target, fill } = start
  const from = target.isFolded ? (target.folded ?? 0) : target.size
  let wanted = from + delta
  // A panel open under its smallest size (shrunk by the window, or sharing
  // too little room) stops at the size it shows, without a jump.
  const floor = target.isFolded ? target.min : Math.min(target.min, from)
  if (wanted < floor - EPSILON) {
    if (target.folded !== null && wanted < (floor + target.folded) / 2) {
      return { size: null, folded: true, fillFolded: false }
    }
    wanted = floor
  }
  const largest = from + start.fillRoom
  if (fill !== null && fill.folded !== null && !fill.isFolded) {
    // What the panel that fills would keep, pushed below its smallest size.
    const fillLeft = fill.min - (wanted - largest)
    if (fillLeft < (fill.min + fill.folded) / 2) {
      return { size: largest + fill.min - fill.folded, folded: false, fillFolded: true }
    }
  }
  wanted = Math.min(wanted, largest)
  // Too little room to open the panel at its smallest size: it stays folded.
  if (target.isFolded && wanted < target.min - EPSILON) {
    return { size: null, folded: true, fillFolded: false }
  }
  return { size: wanted, folded: false, fillFolded: false }
}

/**
 * Sizes of the open panels beyond a line once the panel of the line has taken
 * `taken` pixels from them (negative: given back to them), in proportion to
 * the sizes they had at the start of the drag. A panel that would go below
 * its smallest size stops there, and the others take the rest; a panel open
 * under its smallest size keeps the size it shows as its smallest one, as in
 * `dragSizes`. Given back, the room has no bound.
 *
 * @param others Open panels beyond the line, at the start of the drag.
 * @param taken Room taken from them, in pixels.
 * @return Size of each panel, in the order of `others`.
 */
export function shareSizes(others: DragPanel[], taken: number): number[] {
  const sizes = others.map((panel) => panel.size)
  let left = taken
  let sharing = others.map((_, index) => index)
  while (sharing.length > 0 && Math.abs(left) > EPSILON) {
    const total = sharing.reduce((sum, index) => sum + sizes[index]!, 0)
    const part = (index: number): number =>
      total > EPSILON ? (left * sizes[index]!) / total : left / sharing.length
    if (left < 0) {
      // Given back: each one grows in proportion, without bound.
      for (const index of sharing) {
        sizes[index] = sizes[index]! - part(index)
      }
      break
    }
    // Taken: the panels that would go below their smallest size stop there.
    const floor = (index: number): number => Math.min(others[index]!.min, others[index]!.size)
    const stopped = sharing.filter((index) => sizes[index]! - part(index) < floor(index) - EPSILON)
    if (stopped.length === 0) {
      for (const index of sharing) {
        sizes[index] = sizes[index]! - part(index)
      }
      break
    }
    for (const index of stopped) {
      left -= sizes[index]! - floor(index)
      sizes[index] = floor(index)
    }
    sharing = sharing.filter((index) => !stopped.includes(index))
  }
  return sizes
}
