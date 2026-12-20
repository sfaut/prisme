import { describe, expect, it } from 'vitest'

import { compareCatalogs, flattenArea, keysUsed, parametersOf } from '../catalog'

describe('flattenArea', () => {
  it('gives dotted paths under the name of the area', () => {
    const flat = flattenArea('console', { run: { label: 'Run', hint: 'Run it' }, clear: 'Clear' })
    expect([...flat]).toEqual([
      ['console.run.label', 'Run'],
      ['console.run.hint', 'Run it'],
      ['console.clear', 'Clear'],
    ])
  })

  it('refuses what is not a text', () => {
    expect(() => flattenArea('console', { count: 3 })).toThrow('console.count')
    expect(() => flattenArea('console', { list: ['a'] })).toThrow('console.list')
  })
})

describe('parametersOf', () => {
  it('lists the named parameters once, sorted', () => {
    expect(parametersOf('{count} ligne | {count} lignes')).toEqual(['count'])
    expect(parametersOf('{ name } a {count} lignes')).toEqual(['count', 'name'])
    expect(parametersOf('Sans paramètre')).toEqual([])
  })
})

describe('compareCatalogs', () => {
  const reference = new Map([
    ['a.one', 'One'],
    ['a.rows', '{count} row | {count} rows'],
    ['a.gone', 'Gone'],
  ])

  it('finds nothing in a complete language', () => {
    const language = new Map([
      ['a.one', 'Un'],
      ['a.rows', '{count} ligne | {count} lignes'],
      ['a.gone', 'Parti'],
    ])
    expect(compareCatalogs(reference, language)).toEqual({
      missing: [],
      orphans: [],
      parameters: [],
    })
  })

  it('reports the missing keys, the orphans and the parameters that differ', () => {
    const language = new Map([
      ['a.one', 'Un'],
      ['a.rows', '{nombre} lignes'],
      ['a.extra', 'Extra'],
    ])
    expect(compareCatalogs(reference, language)).toEqual({
      missing: ['a.gone'],
      orphans: ['a.extra'],
      parameters: [{ key: 'a.rows', expected: ['count'], found: ['nombre'] }],
    })
  })
})

describe('keysUsed', () => {
  it('finds the keys of the calls and of keypath', () => {
    const source = [
      "const a = t('console.run.label')",
      'const b = i18n.global.t("top-bar.title", { count: 2 }, 2)',
      "<p>{{ $t('editor.save') }}</p>",
      '<i18n-t keypath="library.count" tag="span" />',
      "if (te('console.hint')) {}",
    ].join('\n')
    expect(keysUsed(source)).toEqual({
      keys: ['console.run.label', 'top-bar.title', 'editor.save', 'console.hint', 'library.count'],
      dynamic: 0,
    })
  })

  it('counts a key that is not a literal', () => {
    expect(keysUsed('t(key)').dynamic).toBe(1)
    expect(keysUsed('t(`console.${name}`)').dynamic).toBe(1)
    expect(keysUsed("t('console.' + name)").dynamic).toBe(1)
  })

  it('ignores the other functions that end with t', () => {
    expect(keysUsed("split('a.b'); format(x); get(y)")).toEqual({ keys: [], dynamic: 0 })
  })
})
