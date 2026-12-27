/**
 * Writing of a scene: as elements in the page, or as a text for an export. Both go through the
 * same shapes, so that they give the same drawing.
 */

import { FONT_SIZE, type Scene, type Shape } from '../scene/shapes'

const NAMESPACE = 'http://www.w3.org/2000/svg'

/**
 * Attributes of the drawing.
 *
 * @param scene Drawing.
 * @param font Family of its texts.
 */
function rootAttributes({ width, height, label = '' }: Scene, font: string): Shape['attributes'] {
  return {
    width,
    height,
    viewBox: `0 0 ${width} ${height}`,
    'font-family': font,
    'font-size': FONT_SIZE,
    ...(label === '' ? {} : { role: 'img', 'aria-label': label }),
  }
}

/**
 * Value of an attribute: a position keeps two digits, more than a screen shows.
 *
 * @param value Value.
 */
function written(value: number | string): string {
  return typeof value === 'number' ? String(Math.round(value * 100) / 100) : value
}

/**
 * Writes a scene in a page.
 *
 * @param scene Drawing.
 * @param font Family of its texts.
 * @param page Document that owns the elements.
 */
export function toElement(scene: Scene, font: string, page: Document): SVGSVGElement {
  const root = create('svg', rootAttributes(scene, font), page) as SVGSVGElement
  root.append(...scene.shapes.map((shape) => shapeToElement(shape, page)))
  return root
}

/**
 * Writes a shape in a page.
 *
 * @param shape Shape.
 * @param page Document that owns the element.
 */
export function shapeToElement(shape: Shape, page: Document): Element {
  const { name, attributes, text, children = [] } = shape
  const element = create(name, attributes, page)
  if (text !== undefined) element.textContent = text
  element.append(...children.map((child) => shapeToElement(child, page)))
  return element
}

/**
 * Creates an element of SVG.
 *
 * @param name Its name.
 * @param attributes Its attributes.
 * @param page Document that owns it.
 */
function create(name: string, attributes: Shape['attributes'], page: Document): Element {
  const element = page.createElementNS(NAMESPACE, name)
  for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, written(value))
  return element
}

/**
 * Characters that a text of XML cannot hold as they are.
 */
const ESCAPES: Record<string, string> = {
  '&': '&amp;',
  '<': '&lt;',
  '>': '&gt;',
  '"': '&quot;',
}

/**
 * Escapes a text for XML, and leaves out the control characters, which it forbids.
 *
 * @param text Text.
 */
function escape(text: string): string {
  return text
    .replace(/[&<>"]/g, (one) => ESCAPES[one] as string)
    .replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f]/g, '')
}

/**
 * Writes a scene as a text.
 *
 * @param scene Drawing.
 * @param font Family of its texts.
 */
export function toText(scene: Scene, font: string): string {
  const write = (attributes: Shape['attributes']) =>
    Object.entries(attributes)
      .map(([key, value]) => ` ${key}="${escape(written(value))}"`)
      .join('')
  const build = ({ name, attributes, text = '', children = [] }: Shape): string =>
    `<${name}${write(attributes)}>${escape(text)}${children.map(build).join('')}</${name}>`
  const content = scene.shapes.map(build).join('')
  return `<svg xmlns="${NAMESPACE}"${write(rootAttributes(scene, font))}>${content}</svg>`
}
