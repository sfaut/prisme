/**
 * Rules of the settings: what a key accepts, its default, and the error that names it. A schema
 * puts them together (`schema.ts`), and `settle` turns the settings given into complete ones.
 *
 * A rule hands its errors over to who reads it: a drawing stops at the first one (`raise`), a check
 * gathers them all (`checkChart`), the default then standing for the value refused.
 */

import { ChartError, nameOf } from '../messages'

/**
 * Receives an error, with the name of the key at fault.
 */
export type Refuse = (error: ChartError, path: string) => void

/**
 * Stops at the first error.
 *
 * @param error Error met.
 * @throws ChartError Always.
 */
export const raise: Refuse = (error) => {
  throw error
}

/**
 * What a type does not say of a value, in the words of JSON Schema.
 */
export interface Limits {
  type?: 'integer'
  minimum?: number
  maximum?: number
  exclusiveMinimum?: number
  minItems?: number
  maxItems?: number
  minLength?: number
  pattern?: string
}

/**
 * Rule of one key.
 */
export interface Rule<T> {
  /**
   * Value of a key left out.
   */
  fallback: T

  /**
   * What the key accepts, as an error writes it.
   */
  expected: string

  /**
   * Limits of the numbers, texts or lists accepted, for the JSON Schema of the settings.
   */
  limits?: Limits

  /**
   * Checks a value given.
   *
   * @param value Value given.
   * @param path Name of the key, from the root: `options.line.width`.
   * @param refuse Receives the errors. Default: throws the first one.
   */
  read(value: unknown, path: string, refuse?: Refuse): T
}

/**
 * Settings once settled: every key is there, at every level.
 */
export type Settled<T> = T extends readonly unknown[]
  ? T
  : T extends object
    ? { [Key in keyof T]-?: Settled<Exclude<T[Key], undefined>> }
    : T

/**
 * Rules of the keys of an object, level by level.
 */
export type Schema<T> = {
  [Key in keyof T]-?: [Exclude<T[Key], undefined>] extends [object]
    ? Rule<Settled<Exclude<T[Key], undefined>>> | Schema<Exclude<T[Key], undefined>>
    : Rule<Settled<Exclude<T[Key], undefined>>>
}

/**
 * Error of a value that is not one of those expected.
 *
 * @param path Name of the key.
 * @param value Value given.
 * @param expected What the key accepts.
 */
export function refused(path: string, value: unknown, expected: string): ChartError {
  return new ChartError('setting-type', { path, given: nameOf(value), expected })
}

/**
 * Error of a key left out, which has no default.
 *
 * @param path Name of the key.
 * @param expected What the key accepts.
 */
export function missing(path: string, expected: string): ChartError {
  return new ChartError('setting-missing', { path, expected })
}

/**
 * Whether a value is an object with keys: neither a list nor `null`.
 *
 * @param value Value to look at.
 */
export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

/**
 * Makes a rule from a test: the value is accepted as it is, or refused.
 *
 * @param fallback Default.
 * @param expected What is accepted, as an error writes it.
 * @param accepts Whether a value is accepted.
 * @param limits Limits, in the words of JSON Schema.
 */
export function rule<T>(
  fallback: T,
  expected: string,
  accepts: (value: unknown) => boolean,
  limits: Limits = {},
): Rule<T> {
  return {
    fallback,
    expected,
    limits,
    read(value, path, refuse = raise) {
      if (accepts(value)) return value as T
      refuse(refused(path, value, expected), path)
      return fallback
    },
  }
}

/**
 * A number between two bounds.
 *
 * @param fallback Default.
 * @param min Lowest value.
 * @param max Highest value.
 */
export function number(fallback: number, min = -Infinity, max = Infinity): Rule<number> {
  const bounds =
    max < Infinity ? ` from ${min} to ${max}` : min > -Infinity ? ` of ${min} or more` : ''
  return rule(
    fallback,
    `a number${bounds}`,
    (value) => Number.isFinite(value) && (value as number) >= min && (value as number) <= max,
    {
      ...(min > -Infinity ? { minimum: min } : {}),
      ...(max < Infinity ? { maximum: max } : {}),
    },
  )
}

/**
 * A number above 0.
 *
 * @param fallback Default.
 */
export function above(fallback: number): Rule<number> {
  return rule(
    fallback,
    'a number above 0',
    (value) => Number.isFinite(value) && (value as number) > 0,
    { exclusiveMinimum: 0 },
  )
}

/**
 * A whole number between two bounds.
 *
 * @param fallback Default.
 * @param min Lowest value.
 * @param max Highest value.
 */
export function whole(fallback: number, min = 0, max = Number.MAX_SAFE_INTEGER): Rule<number> {
  const bounded = max < Number.MAX_SAFE_INTEGER
  return rule(
    fallback,
    `a whole number ${bounded ? `from ${min} to ${max}` : `of ${min} or more`}`,
    (value) => Number.isSafeInteger(value) && (value as number) >= min && (value as number) <= max,
    { type: 'integer', minimum: min, ...(bounded ? { maximum: max } : {}) },
  )
}

/**
 * Yes or no.
 *
 * @param fallback Default.
 */
export function flag(fallback: boolean): Rule<boolean> {
  return rule(fallback, 'true or false', (value) => typeof value === 'boolean')
}

/**
 * A text.
 *
 * @param fallback Default.
 */
export function text(fallback: string): Rule<string> {
  return rule(fallback, 'a text', (value) => typeof value === 'string')
}

/**
 * One value among a few.
 *
 * @param fallback Default.
 * @param values Values accepted.
 */
export function choice<const T extends boolean | string>(
  fallback: NoInfer<T>,
  values: readonly T[],
): Rule<T> {
  const expected = values.map((one) => nameOf(one)).join(', ')
  return rule<T>(fallback, expected, (value) => values.includes(value as T))
}

/**
 * A color as the settings write it: hexadecimal, or a variable of the page.
 */
const COLOR =
  /^(#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})|var\(--[a-zA-Z0-9_-]+\)|currentcolor|currentColor)$/

/**
 * A color.
 *
 * @param fallback Default; `'auto'` leaves it to the drawing.
 */
export function color(fallback: string): Rule<string> {
  const free = fallback === 'auto'
  const pattern = free ? COLOR.source.replace('^(', '^(auto|') : COLOR.source
  const accepted = new RegExp(pattern)
  return rule(
    fallback,
    `a color, "#217bf4" or "var(--accent)" for example${free ? ', or "auto"' : ''}`,
    (value) => typeof value === 'string' && accepted.test(value),
    { pattern },
  )
}

/**
 * A number, or the word that stands for one: `'auto'`, `'all'` or `'none'`.
 *
 * @param word Word accepted.
 * @param of Rule of a number given.
 * @param fallback Default, the word unless another one is given.
 */
export function numberOr<const Word extends 'auto' | 'all' | 'none'>(
  word: Word,
  of: Rule<number>,
  fallback: number | Word = word,
): Rule<number | Word> {
  return {
    fallback,
    expected: `${of.expected}, or "${word}"`,
    limits: of.limits,
    read(value, path, refuse = raise) {
      if (value === word) return word
      if (typeof value === 'number') return of.read(value, path, refuse)
      refuse(refused(path, value, this.expected), path)
      return fallback
    },
  }
}

/**
 * Rule of a list.
 */
export interface ListRule<T> extends Rule<T[]> {
  readonly item: Rule<T>
}

/**
 * A list, each item under one rule.
 *
 * @param fallback Default.
 * @param item Rule of an item.
 * @param example What to give. Default: a list.
 */
export function list<T>(fallback: T[], item: Rule<T>, example = 'a list'): ListRule<T> {
  return {
    fallback,
    expected: example,
    item,
    read(value, path, refuse = raise) {
      if (Array.isArray(value)) {
        return value.map((one, index) => item.read(one, `${path}[${index}]`, refuse))
      }
      refuse(refused(path, value, example), path)
      return fallback
    },
  }
}

/**
 * Rule of an object whose keys are free.
 */
export interface NamedRule<T> extends Rule<Record<string, T>> {
  readonly item: Rule<T>
}

/**
 * An object whose keys are free, each value under one rule. Default: none.
 *
 * @param item Rule of a value.
 */
export function named<T>(item: Rule<T>): NamedRule<T> {
  return {
    fallback: {},
    expected: 'an object',
    item,
    read(value, path, refuse = raise) {
      if (!isRecord(value)) {
        refuse(refused(path, value, 'an object'), path)
        return {}
      }
      return Object.fromEntries(
        Object.entries(value).map(([name, one]) => [
          name,
          item.read(one, `${path}["${name}"]`, refuse),
        ]),
      )
    },
  }
}

/**
 * Rule of an object whose keys are known.
 */
export interface RecordRule<T> extends Rule<T> {
  readonly keys: { readonly [Key in keyof T]-?: Rule<Exclude<T[Key], undefined>> }
  readonly required: readonly (keyof T)[]
}

/**
 * An object, each key under its own rule.
 *
 * @param example What to give, as an error writes it.
 * @param keys Rules of the keys.
 * @param required Keys that cannot be left out.
 * @param complete Whether a key left out takes its default, instead of staying out.
 */
export function record<T extends object>(
  example: string,
  keys: RecordRule<T>['keys'],
  required: readonly (keyof T & string)[] = [],
  complete = false,
): RecordRule<T> {
  const rules = Object.entries(keys) as [keyof T & string, Rule<unknown>][]
  return {
    fallback: {} as T,
    expected: example,
    keys,
    required,
    read(value, path, refuse = raise) {
      if (!isRecord(value)) {
        refuse(refused(path, value, example), path)
        return {} as T
      }
      refuseUnknown(value, Object.keys(keys), path, refuse)
      const read = rules.flatMap(([key, one]): [string, unknown][] => {
        const [given, name] = [value[key], `${path}.${key}`]
        if (given !== undefined) return [[key, one.read(given, name, refuse)]]
        if (required.includes(key)) refuse(missing(name, one.expected), name)
        else if (!complete) return []
        return [[key, structuredClone(one.fallback)]]
      })
      return Object.fromEntries(read) as T
    },
  }
}

/**
 * Refuses the keys that an object does not have, naming those it has.
 *
 * @param value Object given.
 * @param known Its keys.
 * @param path Its name.
 * @param refuse Receives the errors.
 */
function refuseUnknown(
  value: Record<string, unknown>,
  known: readonly string[],
  path: string,
  refuse: Refuse,
): void {
  for (const key of Object.keys(value)) {
    if (known.includes(key)) continue
    const name = `${path}.${key}`
    refuse(new ChartError('setting-unknown', { path: name, known: known.join(', ') }), name)
  }
}

/**
 * Completes and checks settings: every key given is checked, every other takes its default. The
 * result is new at every level: what is given is never modified nor kept.
 *
 * @param schema Rules of the keys.
 * @param given Settings given.
 * @param path Name of the settings, for the errors.
 * @param refuse Receives the errors. Default: throws the first one.
 */
export function settle<T extends object>(
  schema: Schema<T>,
  given: unknown,
  path: string,
  refuse: Refuse = raise,
): Settled<T> {
  const right = given === undefined || isRecord(given)
  if (!right) refuse(refused(path, given, 'an object'), path)
  const values = isRecord(given) ? given : {}
  refuseUnknown(values, Object.keys(schema), path, refuse)
  const settled = Object.entries(schema as Record<string, Rule<unknown> | Schema<object>>).map(
    ([key, node]) => {
      const value = values[key]
      const name = `${path}.${key}`
      if (!isRule(node)) return [key, settle(node, value, name, refuse)]
      if (value === undefined) return [key, structuredClone(node.fallback)]
      return [key, node.read(value, name, refuse)]
    },
  )
  return Object.fromEntries(settled) as Settled<T>
}

/**
 * Tells a rule from the rules of a level.
 *
 * @param node Node of a schema.
 */
export function isRule(node: Rule<unknown> | Schema<object>): node is Rule<unknown> {
  return 'read' in node && typeof node.read === 'function'
}
