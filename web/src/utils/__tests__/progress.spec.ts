import { describe, expect, it } from 'vitest'

import { mostAdvanced, percentOf, shareOf } from '../progress'

describe('progress', () => {
  it('measures a share only against a known total', () => {
    expect(shareOf(25, 100)).toBe(0.25)
    expect(shareOf(150, 100)).toBe(1)
    expect(shareOf(3, null)).toBeNull()
    expect(shareOf(3, 0)).toBeNull()
  })

  it('keeps the most advanced of the known estimates', () => {
    expect(mostAdvanced(0.2, null, 0.6)).toBe(0.6)
    expect(mostAdvanced(null, 0)).toBe(0)
    expect(mostAdvanced(null, null)).toBeNull()
  })

  it('reaches 100 % only once the work is done', () => {
    expect(percentOf(0.999)).toBe(99)
    expect(percentOf(1)).toBe(100)
  })
})
