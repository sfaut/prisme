/**
 * Reading of a chart by the reader: with the pointer, the finger, the keyboard or a screen reader.
 * The drawing is a slider: the arrows move it, and its text says the figures.
 */

import { shapeToElement } from '../draw/svg'
import { type Reading, sentenceOf } from '../scene/reading'
import type { Setting } from '../scene/setting'
import type { Scene } from '../scene/shapes'
import { type Anchor, type Surface, surfaceOf } from '../scene/surface'
import { createTooltip } from './tooltip'

/**
 * Drawing that can be read.
 */
interface Drawn {
  scene: Scene
  setting: Setting
  svg: SVGSVGElement
  under: Element
  over: Element
  surface: Surface
}

/**
 * Reads the drawings of a chart.
 */
export interface Reader {
  /**
   * Makes a drawing readable, in place of the one before.
   */
  show(scene: Scene, setting: Setting, svg: SVGSVGElement): void

  /**
   * Leaves the drawing, which goes away.
   */
  clear(): void
  destroy(): void
}

/**
 * Listens to the element of a chart.
 *
 * @param root Element of the chart.
 * @param pick Called when a mark is chosen, by its place and its series.
 */
export function createReader(
  root: HTMLElement,
  pick: (scene: Scene, reading: Reading) => void,
): Reader {
  const page = root.ownerDocument
  const tooltip = createTooltip(root)
  const listening = new AbortController()
  let drawn: Drawn | null = null
  let reading: Reading | null = null
  let touched = false
  let byKeyboard = false

  /**
   * Position of the pointer in the drawing, which the page can show at another size than its own.
   *
   * @param event Event of the pointer.
   */
  function positionIn({ scene, svg }: Drawn, event: MouseEvent): { x: number; y: number } {
    const box = svg.getBoundingClientRect()
    const ratio = box.width > 0 ? scene.width / box.width : 1
    return { x: (event.clientX - box.left) * ratio, y: (event.clientY - box.top) * ratio }
  }

  /**
   * Removes the guides and the tooltip.
   */
  function leave(): void {
    reading = null
    touched = false
    byKeyboard = false
    tooltip.hide()
    drawn?.under.replaceChildren()
    drawn?.over.replaceChildren()
  }

  /**
   * Shows a reading.
   *
   * @param on Drawing.
   * @param next What is read.
   * @param from Where it is read from: the pointer, or the mark that the keyboard reached.
   */
  function read(on: Drawn, next: Reading, from: Anchor): void {
    const { scene, setting, svg, under, over, surface } = on
    reading = next
    const guides = surface.guides(next, from.x, from.y)
    under.replaceChildren(...guides.under.map((shape) => shapeToElement(shape, page)))
    over.replaceChildren(...guides.over.map((shape) => shapeToElement(shape, page)))
    const told = surface.content(next)
    say(on, next.place, sentenceOf(told))
    const { tooltip: options } = setting.options
    if (options.trigger === 'none') return
    const box = svg.getBoundingClientRect()
    const ratio = scene.width > 0 && box.width > 0 ? box.width / scene.width : 1
    const { x, y, box: mark } = options.place === 'pointer' ? from : surface.beside(next)
    const { left, right, top, bottom } = mark ?? { left: x, right: x, top: y, bottom: y }
    const around = {
      left: box.left + left * ratio,
      right: box.left + right * ratio,
      top: box.top + top * ratio,
      bottom: box.top + bottom * ratio,
    }
    tooltip.show(told, around, options, setting.theme)
  }

  /**
   * Gives a screen reader the place read and its figures.
   *
   * @param on Drawing.
   * @param place Place read.
   * @param text Its figures.
   */
  function say({ svg, surface }: Drawn, place: number, text: string): void {
    svg.setAttribute('aria-valuenow', String(surface.places.indexOf(place) + 1))
    svg.setAttribute('aria-valuetext', text)
  }

  /**
   * Reads a place chosen with the keyboard.
   *
   * @param on Drawing.
   * @param next Place and series.
   */
  function readPlace(on: Drawn, next: Reading): void {
    read(on, next, on.surface.beside(next))
    byKeyboard = true
  }

  /**
   * Reads what is under the pointer.
   *
   * @param event Event of the pointer.
   */
  function point(event: PointerEvent): void {
    if (drawn === null) return
    const { x, y } = positionIn(drawn, event)
    const next = drawn.surface.find(x, y)
    if (next === null) return leave()
    touched = event.pointerType === 'touch'
    byKeyboard = false
    read(drawn, next, { x, y })
  }

  /**
   * Shows the outline of the focus for the keyboard alone: browsers draw it around an SVG that is
   * clicked too, unlike the other elements.
   *
   * @param on Drawing.
   */
  function outline({ svg }: Drawn): void {
    svg.style.outline = svg.matches(':focus-visible') ? '' : 'none'
  }

  /**
   * Moves with the arrows, chooses with Enter, leaves with Escape.
   *
   * @param event Key.
   */
  function press(event: KeyboardEvent): void {
    if (drawn === null || event.target !== drawn.svg) return
    if (event.ctrlKey || event.altKey || event.metaKey) return
    outline(drawn)
    const { key } = event
    if (key === 'Escape') {
      if (reading === null) return
      // The tooltip closes, not the window that holds the chart.
      event.stopPropagation()
      return leave()
    }
    if (key === 'Enter' || key === ' ') {
      event.preventDefault()
      if (reading !== null) pick(drawn.scene, reading)
      return
    }
    const next = drawn.surface.move(key, reading)
    if (next === null) return
    event.preventDefault()
    readPlace(drawn, next)
  }

  const { signal } = listening
  root.addEventListener('pointermove', point, { signal })
  root.addEventListener('pointerdown', point, { signal })
  root.addEventListener(
    'pointerleave',
    () => {
      // A finger that goes up leaves what it showed, until it touches elsewhere.
      if (!touched) leave()
    },
    { signal },
  )
  root.addEventListener('pointercancel', leave, { signal })
  root.addEventListener('keydown', press, { signal })
  root.addEventListener('focusout', leave, { signal })
  root.addEventListener(
    'focusin',
    () => {
      if (drawn === null) return
      outline(drawn)
      if (reading !== null || !drawn.svg.matches(':focus-visible')) return
      readPlace(drawn, { place: drawn.surface.places[0] ?? 0, series: -1 })
    },
    { signal },
  )
  root.addEventListener(
    'click',
    (event) => {
      if (drawn === null) return
      const { x, y } = positionIn(drawn, event)
      const chosen = drawn.surface.pick(x, y)
      if (chosen !== null) pick(drawn.scene, chosen)
    },
    { signal },
  )
  page.addEventListener(
    'pointerdown',
    (event) => {
      if (touched && !root.contains(event.target as Node | null)) leave()
    },
    { signal },
  )
  // The tooltip stands in the window, the chart in the page: they part when the page scrolls. With
  // the keyboard, the page scrolls to show the chart, and the tooltip follows it.
  const follow = () => {
    if (drawn === null || reading === null) return
    if (byKeyboard) readPlace(drawn, reading)
    else leave()
  }
  page.addEventListener('scroll', follow, { signal, capture: true })

  return {
    show(scene, setting, svg) {
      leave()
      const surface = setting.options.interactive ? surfaceOf(scene, setting) : null
      if (surface === null) {
        drawn = null
        return
      }
      const group = () => shapeToElement({ name: 'g', attributes: {} }, page)
      const { places } = surface
      drawn = { scene, setting, svg, under: group(), over: group(), surface }
      svg.prepend(drawn.under)
      svg.append(drawn.over)
      svg.setAttribute('role', 'slider')
      svg.setAttribute('tabindex', '0')
      svg.setAttribute('aria-orientation', surface.orientation)
      svg.setAttribute('aria-valuemin', '1')
      svg.setAttribute('aria-valuemax', String(Math.max(1, places.length)))
      const [place] = places
      if (place === undefined) return
      say(drawn, place, sentenceOf(surface.content({ place, series: -1 })))
    },
    clear() {
      leave()
      drawn = null
    },
    destroy() {
      leave()
      drawn = null
      listening.abort()
    },
  }
}
