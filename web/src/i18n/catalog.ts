/**
 * Comparison of the catalogs of messages of the languages (`src/locales/<language>/<area>.yaml`).
 *
 * The tests and the generator of the typing of the keys read the catalogs as written by the
 * contributors, then use these functions: a catalog is flattened to `area.key.subkey` paths, each
 * language is compared with English (the reference of the keys), and the parameters of each
 * message (`{count}`) must be the same in every language. The functions are pure: reading the
 * files is the job of the tests (`__tests__/localeFiles.ts`).
 */

/**
 * Messages of a language, flattened: dotted path of the key, then its text.
 */
export type FlatCatalog = ReadonlyMap<string, string>

/**
 * Differences between a language and the reference.
 */
export interface CatalogDifferences {
  /**
   * Keys of the reference that the language does not have.
   */
  missing: string[]
  /**
   * Keys of the language that the reference does not have.
   */
  orphans: string[]
  /**
   * Keys whose parameters differ from those of the reference.
   */
  parameters: { key: string; expected: string[]; found: string[] }[]
}

/**
 * Flattens the messages of an area to dotted paths under the name of the area.
 *
 * @param area
 *     Name of the area (the file without its extension), first part of every key.
 * @param messages
 *     Content of the file: nested objects down to the texts.
 * @param flat
 *     Catalog filled in; a new one by default.
 * @throws Error
 *     A value that is neither an object nor a text (a number, a list), which a message cannot be.
 */
export function flattenArea(
  area: string,
  messages: unknown,
  flat: Map<string, string> = new Map(),
): Map<string, string> {
  const visit = (path: string, value: unknown): void => {
    if (typeof value === 'string') {
      flat.set(path, value)
    } else if (typeof value === 'object' && value !== null && !Array.isArray(value)) {
      for (const [key, child] of Object.entries(value)) visit(`${path}.${key}`, child)
    } else {
      throw new Error(`${path}: a message is a text, or an object of messages`)
    }
  }
  visit(area, messages)
  return flat
}

/**
 * Parameters of a message, sorted and without duplicates: `{count} ligne | {count} lignes` gives
 * `['count']`. Named parameters only, as written in `{name}`.
 *
 * @param message Text of the message.
 */
export function parametersOf(message: string): string[] {
  const names = new Set<string>()
  for (const match of message.matchAll(/\{\s*([A-Za-z_][A-Za-z0-9_]*)\s*\}/g)) {
    names.add(match[1] as string)
  }
  return [...names].sort()
}

/**
 * Compares a language with the reference.
 *
 * @param reference Catalog of the reference language (English).
 * @param language Catalog of the language compared.
 */
export function compareCatalogs(reference: FlatCatalog, language: FlatCatalog): CatalogDifferences {
  const differences: CatalogDifferences = { missing: [], orphans: [], parameters: [] }
  for (const [key, text] of reference) {
    const found = language.get(key)
    if (found === undefined) {
      differences.missing.push(key)
      continue
    }
    const expected = parametersOf(text)
    const actual = parametersOf(found)
    if (expected.join() !== actual.join()) {
      differences.parameters.push({ key, expected, found: actual })
    }
  }
  for (const key of language.keys()) {
    if (!reference.has(key)) differences.orphans.push(key)
  }
  return differences
}

/**
 * Keys of the messages that a source file writes, found in its calls `t('area.key')`,
 * `$t('area.key')`, `te(...)` and in the attribute `keypath` of `<i18n-t>`.
 *
 * A key is always a literal text, so that a search in the code finds where each message is used
 * (`docs/roadmaps/I18N.md`, decision 13): a call whose first argument is anything else is counted
 * in `dynamic`, and the tests refuse it.
 *
 * @param source Text of a `.vue` or `.ts` file.
 */
export function keysUsed(source: string): { keys: string[]; dynamic: number } {
  const keys: string[] = []
  let dynamic = 0
  for (const match of source.matchAll(/(?<![\w])\$?(?:t|te)\(\s*([^)\s,][^,)]*)/g)) {
    const argument = (match[1] as string).trim()
    const literal = /^(['"`])([A-Za-z][\w-]*(?:\.[\w-]+)+)\1$/.exec(argument)
    if (literal) keys.push(literal[2] as string)
    else dynamic++
  }
  for (const match of source.matchAll(/\bkeypath=(['"])([^'"]+)\1/g)) keys.push(match[2] as string)
  return { keys, dynamic }
}
