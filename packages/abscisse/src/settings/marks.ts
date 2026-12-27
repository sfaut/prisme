/**
 * Rules of the marks of the kind `unit`, of their arrangement, and of what a gauge shows on its
 * dial.
 */

import type {
  GaugeZone,
  GaugeTarget,
  ShapeName,
  CustomImage,
  CustomShape,
  UnitOptions,
} from '../contracts/options'
import {
  color,
  flag,
  isRecord,
  number,
  refused,
  refuseUnknown,
  type Rule,
  type Settled,
  text,
} from './rules'

type Shape = Settled<NonNullable<UnitOptions['shape']>>
type Layout = Settled<NonNullable<UnitOptions['layout']>>

/**
 * Names of the shapes known.
 */
export const SHAPE_NAMES: readonly ShapeName[] = [
  'triangle',
  'diamond',
  'hexagon',
  'star',
  'heart',
  'drop',
  'house',
  'person',
  'tree',
  'bolt',
]

/**
 * Addresses of an image: of the page, of the web, or a file written in the address. No other
 * scheme is let in.
 */
const ADDRESS = /^(?:https?:|data:image\/|(?![a-z][a-z\d+.-]*:))/i

/**
 * Reads a shape of one's own.
 *
 * @param value Shape given.
 * @param path Its name.
 */
function readShape(value: Record<string, unknown>, path: string): Required<CustomShape> {
  refuseUnknown(value, ['path', 'viewBox'], path)
  const own = { path: text('').read(value.path, `${path}.path`) }
  if (value.viewBox === undefined) return { ...own, viewBox: [0, 0, 100, 100] }
  const { viewBox: box } = value
  const whole = Array.isArray(box) && box.length === 4 && box.every(Number.isFinite)
  if (!whole || !(box[2] > 0) || !(box[3] > 0)) {
    throw refused(`${path}.viewBox`, box, 'four numbers, [0, 0, 24, 24] for example')
  }
  return { ...own, viewBox: [...box] as number[] }
}

/**
 * Reads an image.
 *
 * @param value Image given.
 * @param path Its name.
 */
function readImage(value: Record<string, unknown>, path: string): Required<CustomImage> {
  refuseUnknown(value, ['image', 'tinted'], path)
  const { image, tinted } = value
  if (typeof image !== 'string' || image === '' || !ADDRESS.test(image.trim())) {
    throw refused(`${path}.image`, image, 'the address of an image')
  }
  return { image, tinted: tinted === undefined ? true : flag(true).read(tinted, `${path}.tinted`) }
}

/**
 * Rule of a name among a few, or of a shape of one's own.
 *
 * @param fallback Default.
 * @param names Names accepted.
 */
const named = <T extends string>(fallback: T, names: readonly T[]) => ({
  fallback,
  /**
   * Whether a value is one of the names.
   */
  knows: (value: unknown): value is T => names.includes(value as T),
  known: names.map((name) => `"${name}"`).join(', '),
})

const SHAPES = named('circle', ['circle', 'square', ...SHAPE_NAMES])
const LAYOUTS = named('grid', [
  'grid',
  'circle',
  'half-circle',
  'groups',
  'columns',
  'funnel',
  ...SHAPE_NAMES,
])

/**
 * Rule of the shape of the marks.
 */
export const shapeRule: Rule<Shape> = {
  fallback: SHAPES.fallback,
  read(value, path) {
    if (SHAPES.knows(value)) return value
    if (isRecord(value) && 'image' in value) return readImage(value, path)
    if (isRecord(value)) return readShape(value, path)
    throw refused(path, value, `${SHAPES.known}, { path } or { image }`)
  },
}

/**
 * Rule of the arrangement.
 */
export const layoutRule: Rule<Layout> = {
  fallback: LAYOUTS.fallback,
  read(value, path) {
    if (LAYOUTS.knows(value)) return value
    if (isRecord(value)) return readShape(value, path)
    throw refused(path, value, `${LAYOUTS.known} or { path }`)
  },
}

/**
 * Reads a zone of a dial.
 *
 * @param value Zone given.
 * @param path Its name.
 */
export function readZone(value: unknown, path: string): Required<GaugeZone> {
  if (!isRecord(value)) throw refused(path, value, '{ from: 0, to: 50, color: "#16a34a" }')
  refuseUnknown(value, ['from', 'to', 'color', 'label'], path)
  const from = number(0).read(value.from, `${path}.from`)
  return {
    from,
    to: number(0, from).read(value.to, `${path}.to`),
    color: color('#000000').read(value.color, `${path}.color`),
    label: value.label === undefined ? '' : text('').read(value.label, `${path}.label`),
  }
}

/**
 * Reads a value to reach.
 *
 * @param value Target given.
 * @param path Its name.
 */
export function readTarget(value: unknown, path: string): Required<GaugeTarget> {
  if (!isRecord(value)) throw refused(path, value, '{ at: 80 }')
  refuseUnknown(value, ['at', 'label', 'color'], path)
  return {
    at: number(0).read(value.at, `${path}.at`),
    label: value.label === undefined ? '' : text('').read(value.label, `${path}.label`),
    color: value.color === undefined ? 'auto' : color('auto').read(value.color, `${path}.color`),
  }
}
