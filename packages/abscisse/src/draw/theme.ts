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
  axis: ['--abscisse-axis', '#e4e4e7'],
  surface: ['--abscisse-surface', '#ffffff'],
  warning: ['--abscisse-warning', '#a16207'],
  error: ['--abscisse-error', '#dc2626'],
  tooltipSurface: ['--abscisse-tooltip-surface', '#27272a'],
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
  axis: `var(${VARIABLES.axis.join(', ')})`,
  surface: `var(${VARIABLES.surface.join(', ')})`,
  warning: `var(${VARIABLES.warning.join(', ')})`,
  error: `var(${VARIABLES.error.join(', ')})`,
  tooltipSurface: `var(${VARIABLES.tooltipSurface.join(', ')})`,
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
  const value = ([name, fallback]: readonly [string, string]) => {
    const own = style.getPropertyValue(name).trim()
    return own === '' ? fallback : plainColor(own, element)
  }
  return {
    text: value(VARIABLES.text),
    muted: value(VARIABLES.muted),
    axis: value(VARIABLES.axis),
    surface: value(VARIABLES.surface),
    warning: value(VARIABLES.warning),
    error: value(VARIABLES.error),
    tooltipSurface: value(VARIABLES.tooltipSurface),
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
  const own = getComputedStyle(element).getPropertyValue(name).trim()
  return own === '' ? 'currentColor' : plainColor(own, element)
}

/**
 * Colors already turned into their digits, by what the browser computes for them.
 */
const PLAIN = new Map<string, string>()

/**
 * Writes a color by its digits, `#217bf4`: a page can use `light-dark()`, `oklch()` or another
 * variable, which a drawing exported cannot, and on which no text could choose its color.
 *
 * @param color Color of the page.
 * @param element Element where it is used, whose light or dark mode counts.
 */
function plainColor(color: string, element: Element): string {
  if (color.startsWith('#')) return color
  const probe = element.ownerDocument.createElement('span')
  probe.style.color = color
  element.append(probe)
  const computed = getComputedStyle(probe).color
  probe.remove()
  const known = PLAIN.get(computed)
  if (known !== undefined) return known
  // Without a canvas, on a server or in a test, the color stays as the page writes it.
  const context =
    typeof OffscreenCanvas === 'undefined' ? null : new OffscreenCanvas(1, 1).getContext('2d')
  if (context === null) return color
  context.fillStyle = computed
  context.fillRect(0, 0, 1, 1)
  const [red = 0, green = 0, blue = 0] = context.getImageData(0, 0, 1, 1).data
  const digits = [red, green, blue].map((part) => part.toString(16).padStart(2, '0'))
  const plain = `#${digits.join('')}`
  PLAIN.set(computed, plain)
  return plain
}
