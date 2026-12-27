/**
 * Rules of the settings: what a key accepts, its default, and the error that names it. A schema
 * puts them together (`schema.ts`), and `settle` turns the settings given into complete ones.
 */

import { ChartError, nameOf } from '../messages'

/**
 * Rule of one key.
 */
export interface Rule<T> {
  /**
   * Value of a key left out.
   */
  fallback: T

  /**
   * Checks a value given.
   *
   * @param value Value given.
   * @param path Name of the key, from the root: `options.line.width`.
   * @throws ChartError When the value is not one of those accepted.
   */
  read(value: unknown, path: string): T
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
 * Whether a value is an object with keys: neither a list nor `null`.
 *
 * @param value Value to look at.
 */
export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

/**
 * Rule of a number, which says what it accepts: a word can stand beside it (`numberOr`).
 */
export interface NumberRule extends Rule<number> {
  readonly expected: string
}

/**
 * A number between two bounds.
 *
 * @param fallback Default.
 * @param min Lowest value.
 * @param max Highest value.
 */
export function number(fallback: number, min = -Infinity, max = Infinity): NumberRule {
  const bounds =
    max < Infinity ? ` from ${min} to ${max}` : min > -Infinity ? ` of ${min} or more` : ''
  const expected = `a number${bounds}`
  return {
    fallback,
    expected,
    read(value, path) {
      if (typeof value !== 'number' || !Number.isFinite(value) || value < min || value > max) {
        throw refused(path, value, expected)
      }
      return value
    },
  }
}

/**
 * A number above 0.
 *
 * @param fallback Default.
 */
export function above(fallback: number): NumberRule {
  const expected = 'a number above 0'
  return {
    fallback,
    expected,
    read(value, path) {
      if (typeof value !== 'number' || !Number.isFinite(value) || value <= 0) {
        throw refused(path, value, expected)
      }
      return value
    },
  }
}

/**
 * A whole number between two bounds.
 *
 * @param fallback Default.
 * @param min Lowest value.
 * @param max Highest value.
 */
export function whole(fallback: number, min = 0, max = Number.MAX_SAFE_INTEGER): NumberRule {
  const most = max < Number.MAX_SAFE_INTEGER ? `from ${min} to ${max}` : `of ${min} or more`
  const expected = `a whole number ${most}`
  return {
    fallback,
    expected,
    read(value, path) {
      if (!Number.isInteger(value) || (value as number) < min || (value as number) > max) {
        throw refused(path, value, expected)
      }
      return value as number
    },
  }
}

/**
 * Yes or no.
 *
 * @param fallback Default.
 */
export function flag(fallback: boolean): Rule<boolean> {
  return {
    fallback,
    read(value, path) {
      if (typeof value !== 'boolean') throw refused(path, value, 'true or false')
      return value
    },
  }
}

/**
 * A text.
 *
 * @param fallback Default.
 */
export function text(fallback: string): Rule<string> {
  return {
    fallback,
    read(value, path) {
      if (typeof value !== 'string') throw refused(path, value, 'a text')
      return value
    },
  }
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
  return {
    fallback,
    read(value, path) {
      if (!values.includes(value as T)) {
        throw refused(path, value, values.map((one) => nameOf(one)).join(', '))
      }
      return value as T
    },
  }
}

/**
 * A color as the settings write it: hexadecimal, or a variable of the page.
 */
const COLOR = /^(#([\da-f]{3}|[\da-f]{6})|var\(--[\w-]+\)|currentcolor)$/i

/**
 * A color.
 *
 * @param fallback Default; `'auto'` leaves it to the drawing.
 */
export function color(fallback: string): Rule<string> {
  return {
    fallback,
    read(value, path) {
      if (value === 'auto' && fallback === 'auto') return value
      if (typeof value !== 'string' || !COLOR.test(value)) {
        const word = fallback === 'auto' ? ', or "auto"' : ''
        throw refused(path, value, `a color, "#217bf4" or "var(--accent)" for example${word}`)
      }
      return value
    },
  }
}

/**
 * A number, or the word that stands for one: `'auto'`, `'all'` or `'none'`.
 *
 * @param word Word accepted.
 * @param rule Rule of a number given.
 * @param fallback Default, the word unless another one is given.
 */
export function numberOr<const Word extends 'auto' | 'all' | 'none'>(
  word: Word,
  rule: NumberRule,
  fallback: number | Word = word,
): Rule<number | Word> {
  return {
    fallback,
    read(value, path) {
      if (value === word) return word
      if (typeof value === 'number') return rule.read(value, path)
      throw refused(path, value, `${rule.expected}, or "${word}"`)
    },
  }
}

/**
 * A list, each item under one rule.
 *
 * @param fallback Default.
 * @param item Reads an item.
 */
export function list<T>(fallback: T[], item: Rule<T>['read']): Rule<T[]> {
  return {
    fallback,
    read(value, path) {
      if (!Array.isArray(value)) throw refused(path, value, 'a list')
      return value.map((one, index) => item(one, `${path}[${index}]`))
    },
  }
}

/**
 * An object whose keys are free, each value under one rule. Default: none.
 *
 * @param item Reads a value.
 */
export function named<T>(item: Rule<T>['read']): Rule<Record<string, T>> {
  return {
    fallback: {},
    read(value, path) {
      if (!isRecord(value)) throw refused(path, value, 'an object')
      return Object.fromEntries(
        Object.entries(value).map(([name, one]) => [name, item(one, `${path}["${name}"]`)]),
      )
    },
  }
}

/**
 * Refuses the keys that an object does not have, naming those it has.
 *
 * @param value Object given.
 * @param known Its keys.
 * @param path Its name.
 * @throws ChartError On the first unknown key.
 */
export function refuseUnknown(
  value: Record<string, unknown>,
  known: readonly string[],
  path: string,
): void {
  const stranger = Object.keys(value).find((key) => !known.includes(key))
  if (stranger !== undefined) {
    throw new ChartError('setting-unknown', {
      path: `${path}.${stranger}`,
      known: known.join(', '),
    })
  }
}

/**
 * Completes and checks settings: every key given is checked, every other takes its default. The
 * result is new at every level: what is given is never modified nor kept.
 *
 * @param schema Rules of the keys.
 * @param given Settings given.
 * @param path Name of the settings, for the errors.
 * @throws ChartError On an unknown key or a refused value.
 */
export function settle<T extends object>(
  schema: Schema<T>,
  given: unknown,
  path: string,
): Settled<T> {
  if (given !== undefined && !isRecord(given)) throw refused(path, given, 'an object')
  const values = given ?? {}
  refuseUnknown(values, Object.keys(schema), path)
  const settled = Object.entries(schema as Record<string, Rule<unknown> | Schema<object>>).map(
    ([key, rule]) => {
      const value = values[key]
      const name = `${path}.${key}`
      if (!isRule(rule)) return [key, settle(rule, value, name)]
      return [key, value === undefined ? structuredClone(rule.fallback) : rule.read(value, name)]
    },
  )
  return Object.fromEntries(settled) as Settled<T>
}

/**
 * Tells a rule from the rules of a level.
 *
 * @param node Node of a schema.
 */
function isRule(node: Rule<unknown> | Schema<object>): node is Rule<unknown> {
  return 'read' in node && typeof node.read === 'function'
}
