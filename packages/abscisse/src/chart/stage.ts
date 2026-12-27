/**
 * The place of a chart in the page: one element of its own, inside the one it is given, whose
 * size it follows. Nothing else of the page is touched.
 */

import type { Size } from '../contracts/options'

/**
 * Height of a chart whose container has none of its own, in pixels.
 */
const HEIGHT = 300

/**
 * The element of a chart.
 */
export interface Stage {
  root: HTMLElement

  /**
   * Follows the container, or keeps a size.
   */
  resize(size: 'container' | Size): void

  /**
   * Room of the drawing, `null` when the container is not shown.
   */
  room(): Size | null

  /**
   * Shows a drawing, or a message in its place.
   */
  show(content: Element | string, color?: string): void

  /**
   * Tells that the figures are being read, the last drawing set back when it stays `behind`.
   */
  wait(waiting: boolean, behind?: boolean): void
  remove(): void
}

/**
 * Puts the element of a chart in its container.
 *
 * @param container Element given by the application.
 * @param changed Called when the room changes.
 */
export function createStage(container: HTMLElement, changed: () => void): Stage {
  const page = container.ownerDocument
  const root = page.createElement('div')
  root.className = 'abscisse'
  // The drawing is out of the flow: it never pushes the container it follows.
  root.style.position = 'relative'
  container.append(root)
  let fixed: Size | null = null
  const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(changed)
  observer?.observe(root)

  const stage: Stage = {
    root,
    resize(size) {
      fixed = size === 'container' ? null : size
      root.style.width = fixed === null ? '100%' : `${fixed.width}px`
      root.style.height = fixed === null ? '100%' : `${fixed.height}px`
    },
    room() {
      if (fixed !== null) return fixed
      if (root.clientWidth > 0 && root.clientHeight === 0) root.style.height = `${HEIGHT}px`
      const { clientWidth: width, clientHeight: height } = root
      return width > 0 && height > 0 ? { width, height } : null
    },
    show(content, color = '') {
      let shown = content
      if (typeof shown === 'string') {
        stage.room()
        const message = page.createElement('div')
        message.setAttribute('role', 'status')
        message.textContent = shown
        Object.assign(message.style, {
          position: 'absolute',
          inset: '0',
          display: 'grid',
          placeContent: 'center',
          padding: '1em',
          textAlign: 'center',
          overflowWrap: 'anywhere',
          color,
        })
        shown = message
      } else if ('style' in shown) {
        Object.assign((shown as SVGSVGElement).style, { position: 'absolute', inset: '0' })
      }
      root.replaceChildren(shown)
    },
    wait(waiting, behind = false) {
      if (waiting) root.setAttribute('aria-busy', 'true')
      else root.removeAttribute('aria-busy')
      root.style.opacity = waiting && behind ? '0.5' : ''
    },
    remove() {
      observer?.disconnect()
      root.remove()
    },
  }
  // A message shows in the room of the chart, even when the settings, refused, give no size.
  stage.resize('container')
  return stage
}
