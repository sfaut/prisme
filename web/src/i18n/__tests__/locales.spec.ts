// @vitest-environment node
/**
 * Completeness of the languages (`docs/ROADMAP-I18N.md`, decision 1 and rule 12 of `CLAUDE.md`):
 * every text of Prisme exists in each language that is `complete`, with the same parameters as in
 * English, the reference of the keys. A `partial` language may lack keys, never have extra ones or
 * different parameters. A failure lists the keys, so that the message is the to-do list.
 */
import { describe, expect, it } from 'vitest'

import { compareCatalogs } from '../catalog'
import { FALLBACK_LANGUAGE } from '../languages'
import { languageFolders, readCatalog, readMeta } from './localeFiles'

const reference = readCatalog(FALLBACK_LANGUAGE)

describe.each(languageFolders().filter((code) => code !== FALLBACK_LANGUAGE))('%s', (code) => {
  const differences = compareCatalogs(reference, readCatalog(code))

  it('has no key that English lacks', () => {
    expect(differences.orphans).toEqual([])
  })

  it('writes every message with the parameters of English', () => {
    expect(differences.parameters).toEqual([])
  })

  it('has every message of English when it is complete', () => {
    expect(readMeta(code).status === 'complete' ? differences.missing : []).toEqual([])
  })
})
