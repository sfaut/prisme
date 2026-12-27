// @vitest-environment node
/**
 * The JSON Schema of the settings (`schema.json`), written from the types and the rules, and
 * compared with the check: both accept and refuse the same values, key by key. After a change of
 * the settings, `npm test -- --run --update` writes it again.
 */

import { fileURLToPath } from 'node:url'

import { Ajv2020 } from 'ajv/dist/2020.js'
import { format, resolveConfig } from 'prettier'
import { describe, expect, it } from 'vitest'

import { AROUND } from '../examples/around'
import { BAR } from '../examples/bar'
import { FUNNEL } from '../examples/funnel'
import { GAUGE } from '../examples/gauge'
import { HEATMAP } from '../examples/heatmap'
import { HISTOGRAM } from '../examples/histogram'
import { LINE } from '../examples/line'
import { PIE } from '../examples/pie'
import { RADAR } from '../examples/radar'
import { RANKING } from '../examples/ranking'
import { SANKEY } from '../examples/sankey'
import { UNIT, WAFFLES } from '../examples/unit'
import { checkChart } from '../src/index'
import { readOptions } from '../src/settings/schema'
import { SPEC } from '../src/settings/spec'
import { type JsonSchema, settingsSchema } from '../tools/settingsSchema'

const schema = settingsSchema()
const validate = new Ajv2020({ allowUnionTypes: true }).compile(schema)

/**
 * What a key can be given: each value is right for some and wrong for others.
 */
const VALUES = [
  ...[null, true, false, '', 'x', 'auto', 'all', 'none', '#fff', 'red', 'var(--x)'],
  ...[-1e6, -360.5, -1, 0, 0.01, 0.5, 0.95, 0.99, 1, 1.5, 12, 13, 89, 90, 361, 5000, 5001, 1e6],
  ...[[], {}, ['x'], [1], ['#fff'], { x: 1 }],
]

const definitions = schema.$defs as Record<string, JsonSchema>

/**
 * Goes through the keys of a schema, and gives each one with a way to write a value there.
 */
function* keysOf(
  node: JsonSchema,
  write: (value: unknown) => unknown,
  path: string,
): Generator<{ path: string; node: JsonSchema; write: (value: unknown) => unknown }> {
  yield { path, node, write }
  const { $ref } = node
  const shared = ($ref === undefined ? node : definitions.Dimension) as JsonSchema
  for (const [name, own] of Object.entries(
    (shared.properties ?? {}) as Record<string, JsonSchema>,
  )) {
    yield* keysOf(own, (value) => write({ [name]: value }), `${path}.${name}`)
  }
}

/**
 * The words of a key, wherever they are in its schema.
 */
const wordsOf = (node: JsonSchema): unknown[] => [
  ...((node.enum ?? []) as unknown[]),
  ...((node.anyOf ?? []) as JsonSchema[]).flatMap(wordsOf),
]

const { options, spec } = schema.properties as Record<'options' | 'spec', JsonSchema>
const right = { kind: 'line', x: { field: 'x' }, y: [{ field: 'y' }] }

/**
 * Whether the check refuses nothing.
 */
function accepts(read: (refuse: () => void) => unknown): boolean {
  let refused = 0
  read(() => (refused += 1))
  return refused === 0
}

describe('schema', () => {
  it('is that of the types and of the rules', async () => {
    const file = fileURLToPath(new URL('../schema.json', import.meta.url))
    const config = await resolveConfig(file)
    const text = await format(JSON.stringify(schema), { ...config, parser: 'json' })
    await expect(text).toMatchFileSnapshot(file)
  })

  it.each([...keysOf(options, (value) => value, 'options')])(
    'agrees with the check on $path',
    ({ node, write }) => {
      for (const value of [...VALUES, ...wordsOf(node)]) {
        const given = write(value)
        const checked = accepts((refuse) => readOptions(given, refuse))
        expect([value, validate({ spec: right, options: given })]).toEqual([value, checked])
      }
    },
  )

  it.each(
    [...keysOf(spec, (value) => value, 'spec')]
      .filter(({ path }) => path !== 'spec')
      .map((key) => ({ ...key, top: key.path.split('.')[1] as string })),
  )('agrees with the check on $path', ({ node, write, top }) => {
    for (const value of [...VALUES, ...wordsOf(node)]) {
      const own = (write(value) as Record<string, unknown>)[top]
      const inside = typeof own === 'object' && own !== null && !Array.isArray(own)
      const given = { ...right, [top]: inside ? { field: 'x', ...own } : own }
      // A date is a text that only the check reads.
      const checked = accepts((refuse) => SPEC.read(given, 'spec', refuse))
      expect([value, validate({ spec: given })]).toEqual([value, checked])
    }
  })

  it('accepts the examples, but those that show an error', async () => {
    const lists = [AROUND, BAR, FUNNEL, GAUGE, HEATMAP, HISTOGRAM, LINE, PIE, RADAR, RANKING]
    const examples = [...lists, SANKEY, UNIT, WAFFLES].flat()
    const wrong: Record<string, unknown> = {}
    for (const { title, spec, data, options = {} } of examples) {
      const problems = await checkChart({ spec, data, options })
      const settings = problems.every(({ code }) => !code.startsWith('setting-'))
      expect([title, validate({ spec, options })]).toEqual([title, settings])
      if (problems.length > 0) wrong[title] = problems.map(({ path, text }) => `${path}: ${text}`)
    }
    expect(wrong).toMatchInlineSnapshot(`
      {
        "A loop": [
          "data: the flows go in a loop, which has no beginning: Paris → Lyon → Marseille → Paris",
        ],
        "A negative value": [
          "data: "Games" has a negative value, which no slice can show: use bars",
        ],
        "A setting misspelled": [
          "options.line.widht: options.line.widht is unknown: use width, curve, points, area, areaOpacity, missing",
        ],
      }
    `)
  })
})
