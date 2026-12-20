import { describe, expect, it } from 'vitest'

import { i18n, setLanguage, setupLanguage } from '..'

describe('setLanguage', () => {
  it('makes the language the one of the page', async () => {
    await setLanguage('de')
    expect(i18n.global.locale.value).toBe('de')
    expect(document.documentElement.lang).toBe('de')
    expect(document.documentElement.dir).toBe('ltr')
  })
})

describe('setupLanguage', () => {
  it('takes the choice of the user before the languages of the browser', async () => {
    await setupLanguage('it')
    expect(i18n.global.locale.value).toBe('it')
  })

  it('falls back to a language of the browser, then to English', async () => {
    // jsdom announces `en-US`.
    await setupLanguage(null)
    expect(i18n.global.locale.value).toBe('en')
  })
})
