/**
 * Color of what a name of the data stands for: a series, a slice of the first level, or a node.
 */

import type { Value } from '../contracts/data'
import type { CompleteOptions } from '../settings/schema'

/**
 * Colors of a chart.
 */
type Colors = Pick<CompleteOptions, 'colors' | 'colorsByName'>

/**
 * Name of a value of the data, as the settings and the legend write it.
 *
 * @param value Value.
 */
export function nameOfValue(value: Value): string {
  return value === null ? '—' : String(value)
}

/**
 * The color chosen for a name, else the one of its place in the palette.
 *
 * @param options Colors of the chart.
 * @param place Place in the data.
 * @param name Name.
 */
export function paint({ colors, colorsByName }: Colors, place: number, name: string): string {
  // A series may be called "constructor".
  const own = Object.hasOwn(colorsByName, name) ? colorsByName[name] : undefined
  return own ?? colors[place % colors.length] ?? 'currentColor'
}
