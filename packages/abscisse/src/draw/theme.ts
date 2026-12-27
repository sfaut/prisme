/**
 * Colors and font of the page. A drawing in the page names variables, so that it follows a change
 * of theme by itself; an export, which leaves the page, takes their values.
 */

import type { Theme } from '../scene/shapes'

/**
 * Variables that a page can set, and the values of a page that sets none.
 */
const VARIABLES = {
  text: ['--abscisse-text', '#27272a'],
  muted: ['--abscisse-muted', '#71717a'],
  line: ['--abscisse-line', '#e4e4e7'],
  surface: ['--abscisse-surface', '#ffffff'],
  warning: ['--abscisse-warning', '#a16207'],
  error: ['--abscisse-error', '#dc2626'],
  tooltip: ['--abscisse-tooltip', '#27272a'],
  tooltipText: ['--abscisse-tooltip-text', '#f4f4f5'],
} as const

/**
 * Colors, that of the errors included.
 */
export type Colors = Theme & { error: string }

/**
 * Colors of a drawing in the page.
 */
export const PAGE: Colors = {
  text: `var(${VARIABLES.text.join(', ')})`,
  muted: `var(${VARIABLES.muted.join(', ')})`,
  line: `var(${VARIABLES.line.join(', ')})`,
  surface: `var(${VARIABLES.surface.join(', ')})`,
  warning: `var(${VARIABLES.warning.join(', ')})`,
  error: `var(${VARIABLES.error.join(', ')})`,
  tooltip: `var(${VARIABLES.tooltip.join(', ')})`,
  tooltipText: `var(${VARIABLES.tooltipText.join(', ')})`,
  font: 'inherit',
}

/**
 * Values of the colors and of the font around an element.
 *
 * @param element Element of the chart.
 */
export function resolve(element: Element): Colors {
  const style = getComputedStyle(element)
  const value = ([name, fallback]: readonly [string, string]) =>
    style.getPropertyValue(name).trim() || fallback
  return {
    text: value(VARIABLES.text),
    muted: value(VARIABLES.muted),
    line: value(VARIABLES.line),
    surface: value(VARIABLES.surface),
    warning: value(VARIABLES.warning),
    error: value(VARIABLES.error),
    tooltip: value(VARIABLES.tooltip),
    tooltipText: value(VARIABLES.tooltipText),
    font: style.fontFamily || 'sans-serif',
  }
}

/**
 * Value of a color of a series: that of the variable it names, or the color itself.
 *
 * @param color Color of the settings.
 * @param element Element of the chart.
 */
export function resolveColor(color: string, element: Element): string {
  const name = /^var\((--[\w-]+)\)$/.exec(color)?.[1]
  if (name === undefined) return color
  return getComputedStyle(element).getPropertyValue(name).trim() || 'currentColor'
}
