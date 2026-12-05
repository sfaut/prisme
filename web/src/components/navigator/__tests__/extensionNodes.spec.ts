import { describe, expect, it } from 'vitest'

import type { ExtensionInfo } from '@/api/generated/ExtensionInfo'

import { extensionStatement, extensionsFolder } from '../extensionNodes'

/**
 * Extension of the engine, `name` in the state `state`.
 */
function extension(
  name: string,
  state: ExtensionInfo['state'],
  more: Partial<ExtensionInfo> = {},
): ExtensionInfo {
  return { name, state, built_in: false, version: null, description: '', ...more }
}

const EXTENSIONS = [
  extension('excel', 'loaded', { version: 'ce0987fda4', description: 'Reads Excel files' }),
  extension('json', 'loaded', { built_in: true }),
  extension('spatial', 'installed', { version: '1a2b3c4d5e' }),
  extension('vss', 'available'),
]

describe('extensionStatement', () => {
  it('installs an available extension and loads an installed one', () => {
    expect(extensionStatement(extension('vss', 'available'), false)).toBe('INSTALL vss')
    expect(extensionStatement(extension('spatial', 'installed'), false)).toBe('LOAD spatial')
  })

  it('writes nothing for a loaded extension, nor on a restricted connection', () => {
    expect(extensionStatement(extension('json', 'loaded'), false)).toBeNull()
    expect(extensionStatement(extension('vss', 'available'), true)).toBeNull()
  })
})

describe('extensionsFolder', () => {
  it('shows chargement… until the list is read', () => {
    const folder = extensionsFolder(1, undefined)
    expect(folder.label).toBe('Extensions')
    expect(folder.children?.map((child) => child.entry)).toEqual(['loading'])
  })

  it('counts the installed extensions and lists them all', () => {
    const folder = extensionsFolder(1, { restricted: false, extensions: EXTENSIONS })
    expect(folder.label).toBe('Extensions (3)')
    expect(
      folder.children?.map((child) => [
        child.label,
        child.note,
        child.marker?.kind,
        child.extension,
      ]),
    ).toEqual([
      ['excel', 'ce0987fda4', 'loaded', { available: false, statement: null }],
      ['json', 'intégrée', 'loaded', { available: false, statement: null }],
      ['spatial', '1a2b3c4d5e', undefined, { available: false, statement: 'LOAD spatial' }],
      ['vss', undefined, undefined, { available: true, statement: 'INSTALL vss' }],
    ])
    expect(folder.children?.[0]?.comment).toBe('Reads Excel files')
  })

  it('offers no statement on a restricted connection', () => {
    const folder = extensionsFolder(1, { restricted: true, extensions: EXTENSIONS })
    expect(folder.children?.every((child) => child.extension?.statement === null)).toBe(true)
  })
})
