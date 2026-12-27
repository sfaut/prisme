// @vitest-environment node
/**
 * What the README and the guide show is right: their charts pass the check, and their settings are
 * those of the library.
 */

import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

import { type ChartInput, checkChart, completeOptions } from '../src/index'

const read = (name: string) => readFileSync(new URL(`../${name}`, import.meta.url), 'utf8')
const guide = read('GUIDE.md')
const blocks = [...guide.matchAll(/```json\n(.*?)```/gs)].map(([, text]) => text as string)
const inline = [...guide.matchAll(/`(\{ .*?\})`/g)]
  .map(([, text]) => text as string)
  .filter((text) => !text.includes('"every"') && !text.includes('"month"'))

describe('guide', () => {
  it.each(blocks)('shows a chart that can be drawn: %s', async (text) => {
    expect(await checkChart(JSON.parse(text) as ChartInput)).toEqual([])
  })

  it.each(inline)('shows settings that exist: %s', (text) => {
    expect(() => completeOptions(JSON.parse(text))).not.toThrow()
  })

  it('shows enough of them', () => {
    expect(blocks.length).toBeGreaterThan(1)
    expect(inline.length).toBeGreaterThan(10)
  })
})

describe('package', () => {
  it('names its own version wherever an address does', () => {
    const { version } = JSON.parse(read('package.json')) as { version: string }
    for (const text of [guide, read('README.md')]) {
      const named = [...text.matchAll(/abscisse@([\d.]+)/g)].map(([, one]) => one)
      expect(named.length).toBeGreaterThan(0)
      expect(new Set(named)).toEqual(new Set([version]))
    }
    expect(read('CHANGELOG.md')).toContain(`## v${version} `)
  })
})
