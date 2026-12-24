// @vitest-environment node
/**
 * Keys written in the code (`docs/roadmaps/I18N.md`, decisions 13 and 15): every call
 * `t('area.key')` names a message that English has, in a literal text that a search finds; every
 * message of English is used somewhere. The failure lists the keys.
 */
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

import { keysUsed } from '../catalog'
import { FALLBACK_LANGUAGE } from '../languages'
import { readCatalog, sourceFiles } from './localeFiles'

const used = new Set<string>()
const dynamic: string[] = []
for (const file of sourceFiles()) {
  const found = keysUsed(readFileSync(file, 'utf8'))
  for (const key of found.keys) used.add(key)
  if (found.dynamic > 0) dynamic.push(file)
}
const reference = readCatalog(FALLBACK_LANGUAGE)

describe('the keys of the code', () => {
  it('are literal texts', () => {
    expect(dynamic).toEqual([])
  })

  it('exist in English', () => {
    expect([...used].filter((key) => !reference.has(key))).toEqual([])
  })

  it('cover every message of English', () => {
    expect([...reference.keys()].filter((key) => !used.has(key))).toEqual([])
  })
})
