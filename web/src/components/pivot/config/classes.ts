/**
 * Classes of the numbers of a level of the Pivoteur, as a histogram makes: by their width or by
 * their number, between two bounds if wanted. The engine turns a number of classes into a round
 * width (`crates/pivot/src/classes.rs`).
 */

import type { TypeFamily } from '@/api/generated/TypeFamily'

/**
 * Most classes the engine makes for a number of them.
 */
export const MOST_CLASSES = 10_000

/**
 * Number of classes offered first.
 */
export const DEFAULT_CLASSES = 20

/**
 * Can the values of a column of this family be put in classes?
 *
 * @param family Family of the type of the column.
 */
export function hasClasses(family: TypeFamily | undefined): boolean {
  return family === 'integer' || family === 'decimal' || family === 'float'
}

/**
 * Is a text a number the engine reads exactly, of 38 digits at most?
 *
 * @param text Text.
 */
export function isPlainNumber(text: string): boolean {
  return /^-?\d+(\.\d+)?$/.test(text) && text.replace(/\D/g, '').length <= 38
}

/**
 * Is a text a width of classes?
 *
 * @param text Text.
 */
export function isWidth(text: string): boolean {
  return isPlainNumber(text) && Number(text) > 0
}

/**
 * Is a text a number of classes?
 *
 * @param text Text.
 */
export function isCount(text: string): boolean {
  return /^\d+$/.test(text) && Number(text) >= 1 && Number(text) <= MOST_CLASSES
}

/**
 * Do two bounds leave room for a class? A bound left out leaves some.
 *
 * @param min Lowest value.
 * @param max Highest value.
 */
export function leavesRoom(min: string | undefined, max: string | undefined): boolean {
  return min === undefined || max === undefined || Number(min) < Number(max)
}
