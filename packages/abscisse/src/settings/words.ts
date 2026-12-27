/**
 * The words that stand for a number in the settings: `'auto'` for what the library decides, `'all'`
 * and `'none'` for a limit that nothing reaches.
 */

/**
 * The value given, `null` when it is left to the library.
 *
 * @param value Value of a setting.
 */
export function given<T extends boolean | number | string>(
  value: T | 'auto',
): Exclude<T, 'auto'> | null {
  return value === 'auto' ? null : (value as Exclude<T, 'auto'>)
}

/**
 * The number of a limit, infinite without one.
 *
 * @param value Value of a setting.
 */
export function limitOf(value: number | 'all' | 'none'): number {
  return typeof value === 'number' ? value : Infinity
}
