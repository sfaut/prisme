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
  choice,
  color,
  flag,
  isRecord,
  number,
  raise,
  record,
  type RecordRule,
  refused,
  rule,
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
 * Rule of the box of a shape: left, top, width and height.
 */
const viewBox = rule<number[]>(
  [0, 0, 100, 100],
  'four numbers, [0, 0, 24, 24] for example',
  (box) =>
    Array.isArray(box) &&
    box.length === 4 &&
    box.every(Number.isFinite) &&
    box[2] > 0 &&
    box[3] > 0,
  { minItems: 4, maxItems: 4 },
)

/**
 * Rule of a shape of one's own.
 */
const customShape = record<Required<CustomShape>>(
  '{ path: "M0 0H24V24H0Z", viewBox: [0, 0, 24, 24] }',
  { path: text(''), viewBox },
  ['path'],
  true,
)

/**
 * Rule of an image.
 */
const customImage = record<Required<CustomImage>>(
  '{ image: "leaf.svg" }',
  {
    image: rule(
      '',
      'the address of an image',
      (value) => typeof value === 'string' && value !== '' && ADDRESS.test(value.trim()),
      { minLength: 1 },
    ),
    tinted: flag(true),
  },
  ['image'],
  true,
)

/**
 * Rule of an object, whatever its keys.
 */
export type Form = Rule<object> & {
  readonly keys: Readonly<Record<string, Rule<unknown>>>
  readonly required: readonly string[]
}

/**
 * Rule of a name among a few, or of an object of one's own.
 */
export interface FormRule<T> extends Rule<T> {
  readonly forms: readonly Form[]
}

/**
 * A name among a few, or an object of one's own, known by its first key.
 *
 * @param names Rule of the names.
 * @param forms Rules of the objects, the last one for those that have the key of none.
 */
function nameOr<T>(names: Rule<string>, forms: readonly Form[]): FormRule<T> {
  const firsts = forms.map(({ required }) => String(required[0]))
  const expected = `${names.expected}, ${firsts.map((key) => `{ ${key} }`).join(' or ')}`
  return {
    fallback: names.fallback as T,
    expected,
    forms,
    read(value, path, refuse = raise) {
      if (isRecord(value)) {
        const form = forms.find((_, index) => (firsts[index] as string) in value) ?? forms.at(-1)
        return form?.read(value, path, refuse) as T
      }
      const name = names.read(value, path, () => refuse(refused(path, value, expected), path))
      return name as T
    },
  }
}

/**
 * Rule of the shape of the marks.
 */
export const shapeRule = nameOr<Shape>(choice('circle', ['circle', 'square', ...SHAPE_NAMES]), [
  customImage,
  customShape,
])

/**
 * Rule of the arrangement.
 */
export const layoutRule = nameOr<Layout>(
  choice('grid', ['grid', 'circle', 'half-circle', 'groups', 'columns', 'funnel', ...SHAPE_NAMES]),
  [customShape],
)

const zone = record<Required<GaugeZone>>(
  '{ from: 0, to: 50, color: "#16a34a" }',
  { from: number(0), to: number(0), color: color('#000000'), label: text('') },
  ['from', 'to', 'color'],
  true,
)

/**
 * Rule of a zone of a dial, which ends after its start.
 */
export const zoneRule: RecordRule<Required<GaugeZone>> = {
  ...zone,
  read(value, path, refuse = raise) {
    const read = zone.read(value, path, refuse)
    const { from, to } = isRecord(value) ? value : {}
    if (Number.isFinite(from) && Number.isFinite(to) && (to as number) < (from as number)) {
      refuse(refused(`${path}.to`, to, `a number of ${from as number} or more`), `${path}.to`)
    }
    return read
  },
}

/**
 * Rule of a value to reach.
 */
export const targetRule = record<Required<GaugeTarget>>(
  '{ at: 80 }',
  { at: number(0), label: text(''), color: color('auto') },
  ['at'],
  true,
)
