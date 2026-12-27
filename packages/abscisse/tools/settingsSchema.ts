/**
 * JSON Schema of a chart, for an editor, a form or a model that writes one: the shape and the
 * descriptions come from the types (`src/contracts/`), the limits and the defaults from the rules
 * that check the settings (`src/settings/`). Nothing is written twice.
 *
 * `tests/schema.test.ts` writes it into `schema.json`, and compares it with the check.
 */

import { fileURLToPath } from 'node:url'
import ts from 'typescript'

import type { Rule, Schema as Rules } from '../src/settings/rules'
import { isRule } from '../src/settings/rules'
import { SCHEMA } from '../src/settings/schema'
import { SPEC } from '../src/settings/spec'

/**
 * A schema, or a part of one.
 */
export type JsonSchema = Record<string, unknown>

/**
 * Type that several keys take, written once.
 */
const SHARED = 'Dimension'

/**
 * Rules met on the way down: one key, or a level of keys.
 */
type Node = Rule<unknown> | Rules<object> | undefined

/**
 * What the walk needs at every level.
 */
interface Walk {
  checker: ts.TypeChecker

  /**
   * Whether the defaults of the rules are those of the keys left out.
   */
  defaults: boolean
}

/**
 * Makes the JSON Schema of a chart.
 */
export function settingsSchema(): JsonSchema {
  const file = fileURLToPath(new URL('../src/contracts/chart.ts', import.meta.url))
  const program = ts.createProgram([file], {
    strict: true,
    noEmit: true,
    skipLibCheck: true,
    types: [],
    target: ts.ScriptTarget.ES2023,
    module: ts.ModuleKind.Preserve,
    moduleResolution: ts.ModuleResolutionKind.Bundler,
  })
  const checker = program.getTypeChecker()
  const typeOf = (name: string): ts.Type => {
    for (const source of program.getSourceFiles()) {
      for (const node of source.statements) {
        const named = ts.isInterfaceDeclaration(node) || ts.isTypeAliasDeclaration(node)
        if (named && node.name.text === name) return checker.getTypeAtLocation(node)
      }
    }
    throw new Error(`No type ${name}`)
  }
  const value = { type: ['number', 'string', 'null'] }
  const walk = { checker, defaults: false }
  return {
    $schema: 'https://json-schema.org/draft/2020-12/schema',
    title: 'Abscisse chart',
    description:
      'A chart: what to draw (spec), its figures (data), how to draw it (options). What a kind asks for beyond its keys is told by checkChart.',
    type: 'object',
    properties: {
      spec: {
        description: 'What to draw.',
        ...schemaOf(typeOf('ChartSpec'), SPEC as Rule<unknown>, walk),
      },
      data: {
        description:
          'The figures: a list of rows, or an object of columns of one length. A date is a text, written year first.',
        anyOf: [
          { type: 'array', items: { type: 'object', additionalProperties: value } },
          { type: 'object', additionalProperties: { type: 'array', items: value } },
        ],
      },
      options: {
        description: 'How to draw it. Every key can be left out.',
        ...schemaOf(typeOf('ChartOptions'), SCHEMA, { checker, defaults: true }),
      },
    },
    required: ['spec'],
    additionalProperties: false,
    $defs: {
      [SHARED]: objectOf(typeOf(SHARED), SPEC.keys.x as Rule<unknown>, walk),
    },
  }
}

/**
 * Schema of a type.
 *
 * @param type Type.
 * @param node Its rules.
 * @param walk What the walk needs.
 */
function schemaOf(type: ts.Type, node: Node, walk: Walk): JsonSchema {
  const { checker } = walk
  const members = (type.isUnion() ? type.types : [type]).filter(
    (one) => !(one.flags & ts.TypeFlags.Undefined),
  )
  const limits = node !== undefined && isRule(node) ? (node.limits ?? {}) : {}
  const words = members.filter((one) => one.isStringLiteral()).map((one) => one.value)
  const parts: JsonSchema[] = []
  if (words.length > 0) parts.push({ enum: words })
  if (members.some((one) => one.flags & ts.TypeFlags.BooleanLike)) parts.push({ type: 'boolean' })
  for (const one of members) {
    if (one.flags & ts.TypeFlags.Number) parts.push({ type: 'number', ...limits })
    else if (one.flags & ts.TypeFlags.String) parts.push({ type: 'string', ...limits })
    else if (checker.isArrayType(one)) {
      const [item] = checker.getTypeArguments(one as ts.TypeReference)
      const items = schemaOf(item as ts.Type, under(node, 'item'), walk)
      parts.push({ type: 'array', items, ...limits })
    } else if (one.symbol?.name === SHARED) parts.push({ $ref: `#/$defs/${SHARED}` })
    else if (one.flags & ts.TypeFlags.Object) parts.push(objectOf(one, node, walk))
  }
  return parts.length === 1 ? (parts[0] as JsonSchema) : { anyOf: parts }
}

/**
 * Schema of an object: its keys, or the values of free ones.
 *
 * @param type Type.
 * @param node Its rules.
 * @param walk What the walk needs.
 */
function objectOf(type: ts.Type, node: Node, walk: Walk): JsonSchema {
  const { checker } = walk
  const free = checker.getIndexTypeOfType(type, ts.IndexKind.String)
  if (free !== undefined) {
    return { type: 'object', additionalProperties: schemaOf(free, under(node, 'item'), walk) }
  }
  const symbols = checker.getPropertiesOfType(type)
  const names = symbols.map(({ name }) => name)
  const own = keysOf(node, names)
  const properties = symbols.map((symbol) => {
    const { name } = symbol
    const rule = own?.[name]
    if (rule === undefined) throw new Error(`No rule for the key ${name}`)
    const description = ts
      .displayPartsToString(symbol.getDocumentationComment(checker))
      .replaceAll(/\s+/g, ' ')
      .trim()
    const optional = (symbol.flags & ts.SymbolFlags.Optional) !== 0
    const fallback =
      walk.defaults && optional && isRule(rule) ? { default: rule.fallback } : undefined
    return [
      name,
      {
        ...(description === '' ? {} : { description }),
        ...schemaOf(checker.getTypeOfSymbol(symbol), rule, walk),
        ...fallback,
      },
    ]
  })
  const required = symbols
    .filter((symbol) => (symbol.flags & ts.SymbolFlags.Optional) === 0)
    .map(({ name }) => name)
  return {
    type: 'object',
    properties: Object.fromEntries(properties) as JsonSchema,
    ...(required.length > 0 ? { required } : {}),
    additionalProperties: false,
  }
}

/**
 * Rules of the keys of an object, that of one's own being found among several by its keys.
 *
 * @param node Rules.
 * @param names Keys of the type.
 */
function keysOf(node: Node, names: readonly string[]): Record<string, Node> | undefined {
  if (node === undefined) return undefined
  if (!isRule(node)) return node as Record<string, Node>
  if ('keys' in node) return node.keys as Record<string, Node>
  const forms = 'forms' in node ? (node.forms as { keys: Record<string, Node> }[]) : []
  return forms.find(({ keys }) => names.every((name) => name in keys))?.keys
}

/**
 * Rule held by another.
 *
 * @param node Rule.
 * @param key Where it is held.
 */
function under(node: Node, key: 'item'): Node {
  return node !== undefined && isRule(node) && key in node
    ? (node as unknown as Record<string, Node>)[key]
    : undefined
}
