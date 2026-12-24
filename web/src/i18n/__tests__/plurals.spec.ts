// @vitest-environment node
/**
 * Plurals of the messages (`docs/guides/DEVELOPER.md`, section "Translation of the interface"): a
 * message lists its forms after `|`, at most three (none | one | many; two forms are one | many),
 * none empty; and every call that reads a message with forms passes the number that picks one, as
 * its third argument: without it, the whole text with its bars shows.
 */
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

import { languageFolders, readCatalog, sourceFiles } from './localeFiles'

/**
 * Forms of a message: the parts between its bars, a bar written `{'|'}` being a text.
 *
 * @param message Text of the message.
 */
function formsOf(message: string): string[] {
  return message
    .replaceAll("{'|'}", '')
    .split('|')
    .map((form) => form.trim())
}

/**
 * Number of arguments of the calls that read a key, in a source: `t('key', …)` and `$t('key', …)`.
 *
 * @param source Text of the file.
 * @param key Key read.
 */
function argumentCounts(source: string, key: string): number[] {
  const counts: number[] = []
  const pattern = new RegExp(`\\$?\\bt\\(\\s*'${key.replaceAll('.', '\\.')}'`, 'g')
  for (const match of source.matchAll(pattern)) {
    let depth = 1
    let count = 1
    let quote: string | null = null
    for (let at = match.index + match[0].length; at < source.length && depth > 0; at++) {
      const char = source[at]!
      if (quote !== null) {
        if (char === '\\') at++
        else if (char === quote) quote = null
      } else if (char === "'" || char === '"' || char === '`') {
        quote = char
      } else if ('([{'.includes(char)) {
        depth++
      } else if (')]}'.includes(char)) {
        depth--
      } else if (char === ',' && depth === 1) {
        count++
      }
    }

    counts.push(count)
  }
  return counts
}

const catalogs = languageFolders().map((code) => ({ code, catalog: readCatalog(code) }))

describe('the forms of a message', () => {
  it('are two or three, none empty', () => {
    const wrong: string[] = []
    for (const { code, catalog } of catalogs) {
      for (const [key, message] of catalog) {
        const forms = formsOf(message)
        if (forms.length > 3 || forms.some((form) => form === '')) wrong.push(`${code}: ${key}`)
      }
    }
    expect(wrong).toEqual([])
  })
})

describe('the calls of a message with forms', () => {
  it('pass the number that picks a form', () => {
    const plural = new Set<string>()
    for (const { catalog } of catalogs) {
      for (const [key, message] of catalog) if (formsOf(message).length > 1) plural.add(key)
    }
    const sources = sourceFiles().map((file) => readFileSync(file, 'utf8'))
    const wrong: string[] = []
    for (const key of plural) {
      for (const source of sources) {
        if (argumentCounts(source, key).some((count) => count < 3)) wrong.push(key)
      }
    }
    expect(wrong).toEqual([])
  })
})
