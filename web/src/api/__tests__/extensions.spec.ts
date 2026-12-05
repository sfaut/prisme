import { describe, expect, it } from 'vitest'

import type { ExtensionInfo } from '../generated/ExtensionInfo'
import { extensionStatement } from '../extensions'

/**
 * Extension of the engine, `name` in the state `state`.
 */
function extension(name: string, state: ExtensionInfo['state']): ExtensionInfo {
  return { name, state, built_in: false, version: null, description: '' }
}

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
