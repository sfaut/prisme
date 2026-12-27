/**
 * The tooltip of a chart: a table over the page, beside the pointer or a mark, that never leaves the window
 * and never catches the pointer.
 */

import type { CompleteOptions } from '../settings/schema'
import type { Row, TooltipContent } from '../scene/reading'
import type { Box } from '../scene/room'
import { FONT_SIZE, type Theme } from '../scene/shapes'

/**
 * Distance to what is read, and to the edges of the window.
 */
const AWAY = 14
const EDGE = 8

/**
 * A tooltip.
 */
export interface Tooltip {
  /**
   * Shows what is read, around a place of the window: that of the pointer, or of a mark.
   */
  show(told: TooltipContent, around: Box, options: CompleteOptions['tooltip'], theme: Theme): void
  hide(): void
}

/**
 * Makes the tooltip of a chart, which enters the page the first time it is shown.
 *
 * @param root Element of the chart.
 */
export function createTooltip(root: HTMLElement): Tooltip {
  const page = root.ownerDocument
  const box = page.createElement('div')
  box.className = 'abscisse-tooltip'
  // Read by the drawing itself for a screen reader, which would hear it twice.
  box.setAttribute('aria-hidden', 'true')
  // Over the whole page, a dialog included, whatever contains the chart.
  box.setAttribute('popover', 'manual')
  Object.assign(box.style, {
    position: 'fixed',
    inset: 'auto',
    margin: '0',
    padding: '0.5em 0.75em',
    borderRadius: '4px',
    fontSize: `${FONT_SIZE}px`,
    lineHeight: '1.5',
    pointerEvents: 'none',
    maxWidth: `min(32em, calc(100vw - ${2 * EDGE}px))`,
    width: 'max-content',
    zIndex: '1',
  })

  return {
    show(told, around, options, theme) {
      if (box.parentNode !== root) root.append(box)
      const dark = options.background === 'dark'
      const back = dark ? theme.tooltipSurface : theme.surface
      Object.assign(box.style, {
        background: `color-mix(in srgb, ${back} ${options.opacity * 100}%, transparent)`,
        color: dark ? theme.tooltipText : theme.text,
        border: dark ? 'none' : `1px solid ${theme.axis}`,
        left: '0',
        top: '0',
      })
      box.replaceChildren(...contentOf(told, options, page))
      if (typeof box.showPopover === 'function' && !box.matches(':popover-open')) box.showPopover()
      box.hidden = false
      const { width, height } = box.getBoundingClientRect()
      const view = page.defaultView
      const place = placeAround(around, { width, height }, options.place === 'over', {
        width: page.documentElement.clientWidth || (view?.innerWidth ?? 0),
        height: view?.innerHeight ?? 0,
      })
      box.style.left = `${place.left}px`
      box.style.top = `${place.top}px`
    },
    hide() {
      box.hidden = true
      box.remove()
    },
  }
}

/**
 * Place of the tooltip: at the right of what is read, else at its left, else over or under it.
 *
 * @param around Place of what is read in the window, a point for the pointer.
 * @param size Size of the tooltip.
 * @param over Whether it stands over what is read, whatever room the sides have.
 * @param view Size of the window.
 */
export function placeAround(
  around: Box,
  { width, height }: { width: number; height: number },
  over: boolean,
  view: { width: number; height: number },
): { left: number; top: number } {
  const within = (value: number, size: number, room: number) =>
    Math.max(EDGE, Math.min(room - EDGE - size, value))
  if (!over) {
    const right = around.right + AWAY
    const left = around.left - AWAY - width
    const middle = within((around.top + around.bottom - height) / 2, height, view.height)
    if (right + width <= view.width - EDGE) return { left: right, top: middle }
    if (left >= EDGE) return { left, top: middle }
  }
  const top = around.top - AWAY - height
  return {
    left: within((around.left + around.right - width) / 2, width, view.width),
    top: top >= EDGE ? top : within(around.bottom + 2 * AWAY, height, view.height),
  }
}

/**
 * Content of the tooltip: the value of X, then a line per series.
 *
 * @param told What it says.
 * @param options Settings.
 * @param page Document that owns the elements.
 */
function contentOf(
  { title, rows, total, more }: TooltipContent,
  { swatch, shares }: CompleteOptions['tooltip'],
  page: Document,
): HTMLElement[] {
  const make = (name: string, text = '', style: Partial<CSSStyleDeclaration> = {}) => {
    const element = page.createElement(name)
    element.textContent = text
    Object.assign(element.style, style)
    return element
  }
  const head = make('div', title, { fontWeight: '600', overflowWrap: 'anywhere' })
  const table = make('div', '', {
    display: 'grid',
    gridTemplateColumns: `${swatch ? 'auto ' : ''}1fr auto${shares ? ' auto' : ''}`,
    columnGap: '0.75em',
    alignItems: 'center',
  })
  const figure: Partial<CSSStyleDeclaration> = {
    textAlign: 'end',
    fontVariantNumeric: 'tabular-nums',
    whiteSpace: 'nowrap',
  }
  const line = ({ name, color, value, share, pointed }: Row, square: boolean) => {
    const fontWeight = pointed ? '600' : ''
    const mark = make('span', '', { width: '10px', height: '10px', borderRadius: '1px' })
    if (square) mark.style.background = color
    table.append(
      ...(swatch ? [mark] : []),
      make('span', name, { fontWeight, overflowWrap: 'anywhere' }),
      make('span', value, { ...figure, fontWeight }),
      ...(shares ? [make('span', share, { ...figure, fontWeight })] : []),
    )
  }
  // With a single line, there is nothing to tell it from.
  for (const row of rows) line({ ...row, pointed: row.pointed && rows.length > 1 }, true)
  const rest = { color: '', pointed: false }
  if (more > 0) line({ ...rest, name: `+${more}`, value: '', share: '' }, false)
  if (total !== null) line({ ...rest, ...total }, false)
  return [head, table]
}
