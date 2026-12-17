import { describe, expect, it } from 'vitest'

import { type ShownTabCandidate, nextShownTab } from '../shownTab'

/**
 * Tabs of the ids `ids`, all of the batch `batch`.
 *
 * @param batch Batch of the tabs.
 * @param ids Ids of the tabs.
 */
function of(batch: number, ...ids: number[]): ShownTabCandidate[] {
  return ids.map((id) => ({ id, batch }))
}

describe('nextShownTab', () => {
  it('shows the first tab of a new batch', () => {
    expect(nextShownTab(of(2, 4, 5), of(1, 1, 2), 2)).toBe(4)
    expect(nextShownTab([...of(1, 1, 2), ...of(2, 6)], of(1, 1, 2), 1)).toBe(6)
    expect(nextShownTab(of(1, 3, 4), [], 0)).toBe(3)
  })

  it('shows the first tab of a new batch whose tabs take the ids of the previous ones', () => {
    expect(nextShownTab(of(2, 1, 2, 3), of(1, 1, 2, 3), 3)).toBe(1)
  })

  it('leaves the tab shown when a further result joins its batch', () => {
    expect(nextShownTab(of(2, 4, 5, 6), of(2, 4, 5), 4)).toBe(4)
  })

  it('keeps the tab saved with the editor when its tabs are read', () => {
    expect(nextShownTab(of(1, 3, 4, 5), [], 4)).toBe(4)
  })

  it('shows the first tab when the saved one is no longer there', () => {
    expect(nextShownTab(of(1, 3, 4), [], 9)).toBe(3)
  })

  it('keeps the tab shown, or the first one when it disappears', () => {
    expect(nextShownTab(of(1, 1, 2), of(1, 1, 2, 3), 2)).toBe(2)
    expect(nextShownTab(of(1, 1, 2), of(1, 1, 2, 3), 3)).toBe(1)
    expect(nextShownTab([], of(1, 1), 1)).toBe(0)
  })
})
