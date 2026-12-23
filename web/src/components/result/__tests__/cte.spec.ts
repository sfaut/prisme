import { readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

import { describe, expect, it } from 'vitest'

import type { Flavor } from '@/api/generated/Flavor'
import type { TypeFamily } from '@/api/generated/TypeFamily'
import type { Cell } from '@/api/querySession/state'

import { type CteOptions, cteLiteral, cteStatement, cteString, cteText } from '../cte'
import { viewFrame } from '../resultGrid'

/**
 * Reference files, also run on real servers (`crates/connectors/tests/cte.rs`).
 */
const FIXTURES = resolve(
  dirname(fileURLToPath(import.meta.url)),
  '../../../../../tests/fixtures/export/cte',
)

const input = JSON.parse(readFileSync(resolve(FIXTURES, 'input.json'), 'utf-8')) as {
  reserved: string[]
  columns: string[]
  families: TypeFamily[]
  rows: Cell[][]
}

/**
 * Options of a CTE: MySQL, default modes, indentation of 4.
 *
 * @param changes Options that differ.
 */
function options(changes: Partial<CteOptions> = {}): CteOptions {
  const flavor = changes.flavor ?? 'mysql'
  return {
    flavor,
    source: flavor,
    ansiQuotes: false,
    backslashEscapes: true,
    reserved: new Set(['SELECT']),
    unicodeNames: true,
    indentSize: 4,
    ...changes,
  }
}

/**
 * CTE of the reference of a flavor whose values are cast to the type of
 * their column (`input-<flavor>.json`).
 *
 * @param flavor Flavor of the reference.
 * @param lexical Lexical settings of a session of the flavor.
 */
async function typedCte(flavor: Flavor, lexical: Partial<CteOptions>): Promise<string> {
  const reference = JSON.parse(
    readFileSync(resolve(FIXTURES, `input-${flavor}.json`), 'utf-8'),
  ) as { columns: string[]; declared: string[]; families: TypeFamily[]; rows: Cell[][] }
  const types = reference.families.map((family, index) => ({
    family,
    name: reference.declared[index] ?? '',
  }))
  const frame = viewFrame(
    reference.rows.map((_, index) => index),
    reference.columns.map((_, index) => index),
  )
  return cteText(frame, reference.rows, reference.columns, types, options({ flavor, ...lexical }))
}

describe('CTE', () => {
  it.each([
    ['mysql', false],
    ['mysql', true],
    ['mariadb', false],
    ['mariadb', true],
  ] as [Flavor, boolean][])(
    'writes the reference file of %s byte for byte (modes: %s)',
    async (flavor, modes) => {
      const types = input.families.map((family) => ({ family, name: '' }))
      const frame = viewFrame(
        input.rows.map((_, index) => index),
        input.columns.map((_, index) => index),
      )
      const text = await cteText(
        frame,
        input.rows,
        input.columns,
        types,
        options({
          flavor,
          ansiQuotes: modes,
          backslashEscapes: !modes,
          reserved: new Set(input.reserved),
        }),
      )
      const file = `expected-${flavor}${modes ? '-modes' : ''}.sql`
      expect(`${cteStatement(text, ';')}\n`).toBe(readFileSync(resolve(FIXTURES, file), 'utf-8'))
    },
  )

  it('writes the reference file of sqlite byte for byte', async () => {
    const sqlite = JSON.parse(readFileSync(resolve(FIXTURES, 'input-sqlite.json'), 'utf-8')) as {
      columns: string[]
      families: TypeFamily[]
      rows: Cell[][]
    }
    const types = sqlite.families.map((family) => ({ family, name: '' }))
    const frame = viewFrame(
      sqlite.rows.map((_, index) => index),
      sqlite.columns.map((_, index) => index),
    )
    // The lexical settings of a SQLite session: double quotes for the names,
    // no backslash escapes.
    const text = await cteText(
      frame,
      sqlite.rows,
      sqlite.columns,
      types,
      options({ flavor: 'sqlite', ansiQuotes: true, backslashEscapes: false }),
    )
    expect(`${cteStatement(text, ';')}\n`).toBe(
      readFileSync(resolve(FIXTURES, 'expected-sqlite.sql'), 'utf-8'),
    )
  })

  it.each<[Flavor, Partial<CteOptions>]>([
    // Double quotes for the names, no backslash escapes.
    ['postgresql', { ansiQuotes: true, backslashEscapes: false }],
    // Double quotes and backslash escapes, plain names in ASCII only.
    ['clickhouse', { ansiQuotes: true, unicodeNames: false }],
  ])(
    'writes the reference file of %s byte for byte, each value cast to its type',
    async (flavor, lexical) => {
      expect(`${cteStatement(await typedCte(flavor, lexical), ';')}\n`).toBe(
        readFileSync(resolve(FIXTURES, `expected-${flavor}.sql`), 'utf-8'),
      )
    },
  )

  it('casts the values of another engine to a type that refuses what it cannot hold, for clickhouse', () => {
    const clickhouse = options({ flavor: 'clickhouse', source: 'mysql' })
    expect(cteLiteral('12', 'integer', clickhouse, 'INT')).toBe("'12'::Int256")
    expect(cteLiteral('1.50', 'decimal', clickhouse, 'DECIMAL(10,2)')).toBe(
      "'1.50'::Decimal(76, 38)",
    )
    // `Nullable(…)` would turn a value out of range into NULL.
    expect(cteLiteral(null, 'date', clickhouse, 'DATE')).toBe('NULL')
    expect(cteLiteral('0x6162', 'binary', clickhouse, 'BLOB')).toBe("X'6162'")
    expect(cteLiteral('12:00:00', 'time', clickhouse, 'TIME')).toBe("'12:00:00'")
    expect(cteLiteral('[1]', 'json', clickhouse, 'JSON')).toBe("'[1]'")
  })

  it('casts the values of another engine to the type of their family for postgresql', () => {
    const postgresql = options({ flavor: 'postgresql', source: 'mysql', backslashEscapes: false })
    expect(cteLiteral('1.5', 'float', postgresql, 'DOUBLE')).toBe("'1.5'::double precision")
    expect(cteLiteral('12', 'integer', postgresql, 'INT UNSIGNED')).toBe('12')
    expect(cteLiteral(null, 'date', postgresql, 'DATE')).toBe('NULL::date')
    expect(cteLiteral('2026-00-12', 'date', postgresql, 'DATE')).toBe("'2026-00-12'")
    expect(cteLiteral('0x6162', 'binary', postgresql, 'BLOB')).toBe("'\\x6162'::bytea")
    expect(cteLiteral('101', 'bit', postgresql, 'BIT(3)')).toBe("'101'::bit varying")
    expect(cteLiteral('x', 'enum', postgresql, "ENUM('x')")).toBe("'x'")
    const escapes = { ...postgresql, backslashEscapes: true }
    expect(cteLiteral('0x6162', 'binary', escapes)).toBe("'\\\\x6162'::bytea")
  })

  it('writes a boolean held as a number bare, a word as a string', () => {
    const sqlite = options({ flavor: 'sqlite', backslashEscapes: false })
    expect(cteLiteral('1', 'boolean', sqlite)).toBe('1')
    expect(cteLiteral('true', 'boolean', options({ flavor: 'duckdb' }))).toBe("'true'")
  })

  it('writes the bits and the geometries of SQLite by the class of their value', () => {
    const sqlite = options({ flavor: 'sqlite', backslashEscapes: false })
    expect(cteLiteral('5', 'bit', sqlite)).toBe('5')
    expect(cteLiteral('POINT(1 2)', 'geometry', sqlite)).toBe("'POINT(1 2)'")
    expect(cteLiteral('0x0101', 'geometry', sqlite)).toBe("X'0101'")
    const mysql = options({ flavor: 'mysql', source: 'sqlite' })
    expect(cteLiteral('5', 'bit', mysql)).toBe('5')
    expect(cteLiteral('101', 'bit', options())).toBe("b'101'")
  })

  it('names the types of a column in the dialect of its own engine only', () => {
    const duckdb = options({ flavor: 'duckdb', source: 'postgresql', backslashEscapes: false })
    expect(cteLiteral('{1,2}', 'list', duckdb, 'integer[]')).toBe("'{1,2}'")
  })

  it('writes the form of each dialect, names quoted only when needed', async () => {
    const rows: Cell[][] = [
      ['1', 'Ada', '2026-10-12 09:32:00'],
      ['2', null, null],
    ]
    const columns = ['id', 'name', 'created_at']
    const types = (['integer', 'text', 'datetime'] as TypeFamily[]).map((family) => ({
      family,
      name: '',
    }))
    const frame = viewFrame([0, 1], [0, 1, 2])
    expect(cteStatement(await cteText(frame, rows, columns, types, options()), ';')).toBe(
      [
        'WITH ds (id, name, created_at) AS (',
        '    VALUES',
        "        ROW (1, 'Ada', TIMESTAMP'2026-10-12 09:32:00'),",
        '        ROW (2, NULL, NULL)',
        ')',
        'SELECT ALL id, name, created_at',
        'FROM ds',
        ';',
      ].join('\n'),
    )
    const mariadb = await cteText(
      frame,
      rows,
      columns,
      types,
      options({ flavor: 'mariadb', indentSize: 2 }),
    )
    expect(mariadb).toContain(
      "\n    (1, 'Ada', TIMESTAMP'2026-10-12 09:32:00'),\n    (2, NULL, NULL)\n",
    )
    expect(cteStatement(mariadb, '//').endsWith('\nFROM ds\n//')).toBe(true)
  })

  it('follows the order of the frame, and its sorted rows', async () => {
    const rows: Cell[][] = [
      ['1', 'b'],
      ['2', 'a'],
    ]
    const text = await cteText(viewFrame([1, 0], [1, 0]), rows, ['n', 'l'], [], options())
    expect(text).toContain(
      "WITH ds (l, n) AS (\n    VALUES\n        ROW ('a', '2'),\n        ROW ('b', '1')\n)",
    )
  })

  it('quotes strings according to NO_BACKSLASH_ESCAPES', () => {
    expect(cteString("dit 'oui' a\\b \0", true)).toBe("'dit ''oui'' a\\\\b \\0'")
    expect(cteString("dit 'oui' a\\b \0", false)).toBe("'dit ''oui'' a\\b \0'")
  })

  it('writes numbers as is, floating ones with an exponent, and refuses what is not a number', () => {
    expect(cteLiteral('-3.50', 'decimal', options())).toBe('-3.50')
    expect(cteLiteral('2026', 'year', options())).toBe('2026')
    expect(cteLiteral('1.5', 'float', options())).toBe('1.5E0')
    expect(cteLiteral('1e20', 'float', options())).toBe('1e20')
    expect(cteLiteral('1); DROP TABLE t; --', 'integer', options())).toBe("'1); DROP TABLE t; --'")
    expect(cteLiteral('NaN', 'float', options())).toBe("'NaN'")
  })

  it('types dates, writing a zero month or day as a string for MySQL only', () => {
    expect(cteLiteral('2026-10-12', 'date', options())).toBe("DATE'2026-10-12'")
    expect(cteLiteral('0000-01-01', 'date', options())).toBe("DATE'0000-01-01'")
    expect(cteLiteral('0000-00-00', 'date', options())).toBe("'0000-00-00'")
    expect(cteLiteral('2026-10-00 12:00:00', 'datetime', options())).toBe("'2026-10-00 12:00:00'")
    expect(cteLiteral('0000-00-00', 'date', options({ flavor: 'mariadb' }))).toBe(
      "DATE'0000-00-00'",
    )
    expect(cteLiteral('-838:59:59', 'time', options())).toBe("TIME'-838:59:59'")
  })

  it('casts JSON for MySQL only', () => {
    expect(cteLiteral('[1, 2]', 'json', options())).toBe("CAST('[1, 2]' AS JSON)")
    expect(cteLiteral('[1, 2]', 'json', options({ flavor: 'mariadb' }))).toBe("'[1, 2]'")
  })

  it('writes bytes in hexadecimal or as a binary string, bits as a bit value', () => {
    expect(cteLiteral('0xFF001A', 'binary', options())).toBe("X'FF001A'")
    expect(cteLiteral('abc', 'binary', options())).toBe("_binary'abc'")
    expect(cteLiteral('0x', 'geometry', options())).toBe("X''")
    expect(cteLiteral('00000101', 'bit', options())).toBe("b'101'")
    expect(cteLiteral('0', 'bit', options())).toBe("b'0'")
    expect(cteLiteral('100000000', 'bit', options())).toBe("b'100000000'")
    // A result saved before the bits were written as digits.
    expect(cteLiteral('\u0005', 'bit', options())).toBe("b'101'")
    expect(cteLiteral('0x0100', 'bit', options())).toBe("b'100000000'")
  })

  it('writes dates and times as strings, bytes and bits in hexadecimal for SQLite', () => {
    const sqlite = options({ flavor: 'sqlite', backslashEscapes: false })
    expect(cteLiteral('2026-10-12', 'date', sqlite)).toBe("'2026-10-12'")
    expect(cteLiteral('2026-10-12 09:32:00', 'datetime', sqlite)).toBe("'2026-10-12 09:32:00'")
    expect(cteLiteral('12:00:00', 'time', sqlite)).toBe("'12:00:00'")
    expect(cteLiteral('0xFF001A', 'binary', sqlite)).toBe("X'FF001A'")
    expect(cteLiteral('abc', 'binary', sqlite)).toBe("X'616263'")
    const bits = options({ flavor: 'sqlite', source: 'mysql', backslashEscapes: false })
    expect(cteLiteral('00000101', 'bit', bits)).toBe("X'05'")
    expect(cteLiteral('100000000', 'bit', bits)).toBe("X'0100'")
    expect(cteLiteral('\u0005', 'bit', bits)).toBe("X'05'")
    expect(cteLiteral('a\\b', 'text', sqlite)).toBe("'a\\b'")
    expect(cteLiteral('12.50', 'decimal', sqlite)).toBe('12.50')
  })

  it('casts the lists, structures and maps of DuckDB to the type of their column', () => {
    const duckdb = options({ flavor: 'duckdb', backslashEscapes: false })
    expect(cteLiteral('[1, 2, NULL]', 'list', duckdb, 'INTEGER[]')).toBe(
      "CAST('[1, 2, NULL]' AS INTEGER[])",
    )
    // Its quotes doubled, its backslashes kept: DuckDB reads them back.
    expect(cteLiteral(String.raw`['it\'s', 'a, b']`, 'list', duckdb, 'VARCHAR[]')).toBe(
      String.raw`CAST('[''it\''s'', ''a, b'']' AS VARCHAR[])`,
    )
    expect(cteLiteral("{'a': {'b': [1]}}", 'struct', duckdb, 'STRUCT(a STRUCT(b INTEGER[]))')).toBe(
      "CAST('{''a'': {''b'': [1]}}' AS STRUCT(a STRUCT(b INTEGER[])))",
    )
    expect(cteLiteral('{a=1, b=NULL}', 'map', duckdb, 'MAP(VARCHAR, INTEGER)')).toBe(
      "CAST('{a=1, b=NULL}' AS MAP(VARCHAR, INTEGER))",
    )
    expect(cteLiteral(null, 'list', duckdb, 'INTEGER[]')).toBe('NULL')
    // Without the name of its type, or in a union, a string.
    expect(cteLiteral('[1]', 'list', duckdb)).toBe("'[1]'")
    expect(cteLiteral('2', 'union', duckdb, 'UNION(i INTEGER, s VARCHAR)')).toBe("'2'")
    // Another flavor has no such type: a string.
    expect(cteLiteral('[1]', 'list', options(), 'INTEGER[]')).toBe("'[1]'")
  })

  it('writes the bits of DuckDB as their digits cast to BIT, and its bytes in hexadecimal', () => {
    const duckdb = options({ flavor: 'duckdb', backslashEscapes: false })
    expect(cteLiteral('00000101', 'bit', duckdb, 'BIT')).toBe("CAST('00000101' AS BIT)")
    expect(cteLiteral('0xFF0041', 'binary', duckdb, 'BLOB')).toBe("X'FF0041'")
  })

  it('writes NULL, and every other value as a string', () => {
    expect(cteLiteral(null, 'integer', options())).toBe('NULL')
    expect(cteLiteral('M', 'enum', options())).toBe("'M'")
    expect(cteLiteral('', undefined, options())).toBe("''")
  })

  it('quotes names according to ANSI_QUOTES and the reserved words', async () => {
    const text = await cteText(
      viewFrame([0], [0, 1, 2]),
      [['1', '2', '3']],
      ['select', 'a b', 'ok'],
      [],
      options({ ansiQuotes: true }),
    )
    expect(text.split('\n')[0]).toBe('WITH ds ("select", "a b", ok) AS (')
  })
})
