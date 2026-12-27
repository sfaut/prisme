/**
 * Reading of a chart by the reader: with the pointer, the finger, the keyboard or a screen reader.
 * The drawing is a slider along X: the arrows move it, and its text says the figures.
 */

import { shapeToElement } from '../draw/svg'
import { drawGuides } from '../scene/guides'
import {
  placesToRead,
  readAt,
  type Reading,
  sayReading,
  spotNear,
  tellReading,
} from '../scene/reading'
import type { Setting } from '../scene/setting'
import type { Scene } from '../scene/shapes'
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
  places: number[]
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
   * @param x Position beside which the tooltip stands.
   * @param y Position beside which the tooltip stands.
   */
  function read(on: Drawn, next: Reading, x: number, y: number): void {
    const { scene, setting, svg, under, over } = on
    const { plot } = scene
    if (plot === null) return
    reading = next
    const guides = drawGuides(plot, next, plot.lying ? x : y, setting)
    under.replaceChildren(...guides.under.map((shape) => shapeToElement(shape, page)))
    over.replaceChildren(...guides.over.map((shape) => shapeToElement(shape, page)))
    const told = tellReading(plot, next, setting)
    say(on, next.place, sayReading(told))
    const { tooltip: options } = setting.options
    if (options.trigger === 'none') return
    const box = svg.getBoundingClientRect()
    const ratio = scene.width > 0 && box.width > 0 ? box.width / scene.width : 1
    tooltip.show(told, box.left + x * ratio, box.top + y * ratio, options, setting.theme)
  }

  /**
   * Gives a screen reader the place read and its figures.
   *
   * @param on Drawing.
   * @param place Place read.
   * @param text Its figures.
   */
  function say({ svg, places }: Drawn, place: number, text: string): void {
    svg.setAttribute('aria-valuenow', String(places.indexOf(place) + 1))
    svg.setAttribute('aria-valuetext', text)
  }

  /**
   * Reads a place chosen with the keyboard, beside its highest mark or that of the series chosen.
   *
   * @param on Drawing.
   * @param next Place and series.
   */
  function readPlace(on: Drawn, next: Reading): void {
    const { plot, spots } = on.scene
    if (plot === null) return
    const own = spots.filter(({ place }) => place === next.place)
    const [first] = own.toSorted((a, b) => (plot.lying ? b.x - a.x : a.y - b.y))
    const mark = own.find(({ series }) => series === next.series) ?? first
    const at = plot.positions[next.place] ?? 0
    const { frame, lying } = plot
    const middle = lying ? (frame.left + frame.right) / 2 : (frame.top + frame.bottom) / 2
    const along = mark === undefined ? middle : lying ? mark.x : mark.y
    read(on, next, lying ? along : at, lying ? at : along)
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
    const next = readAt(drawn.scene, x, y, drawn.setting.options.tooltip.trigger)
    if (next === null) return leave()
    touched = event.pointerType === 'touch'
    byKeyboard = false
    read(drawn, next, x, y)
  }

  /**
   * Moves along X, or from one series to another.
   *
   * @param event Key.
   */
  function press(event: KeyboardEvent): void {
    if (drawn === null || event.target !== drawn.svg) return
    if (event.ctrlKey || event.altKey || event.metaKey) return
    const { places, scene } = drawn
    const { key } = event
    if (key === 'Escape') {
      if (reading === null) return
      // The tooltip closes, not the window that holds the chart.
      event.stopPropagation()
      return leave()
    }
    const current = reading ?? { place: places[0] ?? 0, series: -1 }
    if (key === 'Enter' || key === ' ') {
      event.preventDefault()
      if (reading !== null) pick(scene, reading)
      return
    }
    const lying = scene.plot?.lying === true
    const count = scene.plot?.model.series.length ?? 0
    const [before, after, up, down] = lying
      ? ['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight']
      : ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown']
    if (key === up || key === down) {
      event.preventDefault()
      const step = key === down ? 1 : -1
      const series = current.series < 0 ? (step > 0 ? 0 : count - 1) : current.series + step
      return readPlace(drawn, { ...current, series: (series + count) % count })
    }
    const index = places.indexOf(current.place)
    const page = Math.max(1, Math.round(places.length / 10))
    const moves: Record<string, number> = {
      [before as string]: index - 1,
      [after as string]: reading === null ? 0 : index + 1,
      PageUp: index - page,
      PageDown: index + page,
      Home: 0,
      End: places.length - 1,
    }
    const move = moves[key]
    if (move === undefined) return
    event.preventDefault()
    const place = places[Math.max(0, Math.min(places.length - 1, move))]
    if (place !== undefined) readPlace(drawn, { ...current, place })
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
      if (drawn === null || reading !== null || !drawn.svg.matches(':focus-visible')) return
      readPlace(drawn, { place: drawn.places[0] ?? 0, series: -1 })
    },
    { signal },
  )
  root.addEventListener(
    'click',
    (event) => {
      if (drawn === null) return
      const { x, y } = positionIn(drawn, event)
      const spot = spotNear(drawn.scene.spots, x, y)
      if (spot !== null) pick(drawn.scene, spot)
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
      if (scene.plot === null || !setting.options.interactive) {
        drawn = null
        return
      }
      const group = () => shapeToElement({ name: 'g', attributes: {} }, page)
      const places = placesToRead(scene)
      drawn = { scene, setting, svg, under: group(), over: group(), places }
      svg.prepend(drawn.under)
      svg.append(drawn.over)
      svg.setAttribute('role', 'slider')
      svg.setAttribute('tabindex', '0')
      svg.setAttribute('aria-orientation', scene.plot.lying ? 'vertical' : 'horizontal')
      svg.setAttribute('aria-valuemin', '1')
      svg.setAttribute('aria-valuemax', String(Math.max(1, places.length)))
      const [place] = places
      if (place === undefined) return
      say(drawn, place, sayReading(tellReading(scene.plot, { place, series: -1 }, setting)))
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
