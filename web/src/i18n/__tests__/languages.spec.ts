// @vitest-environment node
import { describe, expect, it } from 'vitest'

import { FALLBACK_LANGUAGE, LANGUAGES, resolveLanguage } from '../languages'
import { languageFolders, readMeta } from './localeFiles'

const SUPPORTED = ['de', 'en', 'es', 'fr', 'it']

describe('resolveLanguage', () => {
  it('takes the choice of the user when Prisme has it', () => {
    expect(resolveLanguage('de', ['fr-FR'], SUPPORTED)).toBe('de')
  })

  it('takes the first language of the browser that Prisme has, without its region', () => {
    expect(resolveLanguage(null, ['pt-BR', 'fr-CA', 'en-GB'], SUPPORTED)).toBe('fr')
    expect(resolveLanguage(null, ['IT'], SUPPORTED)).toBe('it')
  })

  it('ignores a choice that Prisme does not have', () => {
    expect(resolveLanguage('xx', ['es'], SUPPORTED)).toBe('es')
  })

  it('falls back to English', () => {
    expect(resolveLanguage(null, ['pt-BR', 'ja'], SUPPORTED)).toBe(FALLBACK_LANGUAGE)
    expect(resolveLanguage(null, [], SUPPORTED)).toBe(FALLBACK_LANGUAGE)
  })
})

describe('the languages of Prisme', () => {
  it('are the five of the roadmap, every one complete', () => {
    expect(LANGUAGES.map((language) => language.code)).toEqual(SUPPORTED)
    expect(LANGUAGES.every((language) => language.status === 'complete')).toBe(true)
  })

  it('have a meta.json that names their folder, their country and their direction', () => {
    const faulty = languageFolders().filter((code) => {
      const meta = readMeta(code)
      return !(
        meta.code === code &&
        meta.name.length > 0 &&
        /^[A-Z]{2}$/.test(meta.country) &&
        ['ltr', 'rtl'].includes(meta.direction) &&
        ['complete', 'partial'].includes(meta.status)
      )
    })
    expect(faulty).toEqual([])
  })
})
