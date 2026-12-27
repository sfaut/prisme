import { shadesOf } from 'abscisse/palette'
import { describe, expect, it } from 'vitest'

import {
  addColor,
  draftFrom,
  moveColor,
  paint,
  recompute,
  removeColor,
  reopenDraft,
} from '../paletteDraft'
import { MOST_COLORS } from '../palettes'

const BLUE = shadesOf('#217bf4')
const RED = shadesOf('#df3d45')

describe('palette being made', () => {
  it('computes the shades of a color again, except the one set by hand', () => {
    const draft = draftFrom('', [BLUE])
    draft.at = { rank: 0, shade: 1 }
    paint(draft, '#ffffff')
    draft.at = { rank: 0, shade: 0 }
    paint(draft, '#df3d45')
    expect(draft.colors[0]).toEqual(['#df3d45', '#ffffff', RED[2]])
    recompute(draft)
    expect(draft.colors[0]).toEqual(RED)
  })

  it('leaves the palette it starts from as it is', () => {
    const source = shadesOf('#217bf4')
    paint(draftFrom('', [source]), '#df3d45')
    expect(source).toEqual(BLUE)
  })

  it('tells the shades set by hand of a palette opened again', () => {
    const draft = reopenDraft({ id: 'own-1', name: 'A', colors: [[BLUE[0], '#ffffff', BLUE[2]]] })
    expect(draft.id).toBe('own-1')
    expect(draft.byHand).toEqual([[false, true, false]])
  })

  it('adds different colors up to the most a palette holds', () => {
    const draft = draftFrom('', [BLUE])
    for (let added = 0; added < MOST_COLORS + 3; added++) addColor(draft)
    const colors = draft.colors.map(([color]) => color)
    expect(colors).toHaveLength(MOST_COLORS)
    expect(new Set(colors).size).toBe(MOST_COLORS)
    expect(draft.at.rank).toBe(MOST_COLORS - 1)
  })

  it('removes a color, never the last one', () => {
    const draft = draftFrom('', [BLUE, RED])
    draft.at = { rank: 1, shade: 0 }
    removeColor(draft)
    removeColor(draft)
    expect(draft.colors).toEqual([BLUE])
    expect(draft.at.rank).toBe(0)
  })

  it('moves a color with the shades it had by hand, within the palette', () => {
    const draft = draftFrom('', [BLUE, RED])
    draft.byHand[0] = [false, true, false]
    moveColor(draft, 0, 9)
    expect(draft.colors).toEqual([RED, BLUE])
    expect(draft.byHand[1]).toEqual([false, true, false])
    expect(draft.at.rank).toBe(1)
  })
})
