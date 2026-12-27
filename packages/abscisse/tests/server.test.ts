// @vitest-environment node
import { expect, it } from 'vitest'

it('is imported on a server, where it computes without a page', async () => {
  expect(typeof document).toBe('undefined')
  const { dataProvider } = await import('../src/index')
  await import('../src/vue')
  await import('../src/element')
  const table = await dataProvider([{ k: 'a', n: 1 }]).read(
    { groups: [{ field: 'k' }], measures: [{ field: 'n', compute: 'sum' }] },
    new AbortController().signal,
  )
  expect(table.columns[1]?.values).toEqual([1])
})
