/**
 * Data as a CTE: the rows of a result written as a `WITH` query that gives
 * them back, to query them again on the same server or on another one
 * (`docs/ideas/EXPORTS.md`, section 4.5).
 *
 * ```sql
 * WITH ds (id, name, created_at) AS (
 *     VALUES
 *         ROW (1, 'Ada', TIMESTAMP'2026-10-12 09:32:00'),
 *         ROW (2, NULL, NULL)
 * )
 * SELECT ALL id, name, created_at
 * FROM ds
 * ;
 * ```
 *
 * MySQL writes each row `ROW (…)`, from 8.0.19; MariaDB and SQLite write it
 * `(…)` and refuse `ROW`. Each value is a literal of its column's type, so
 * that the columns of the CTE keep it (types measured on MySQL 8.0.19 to
 * 9.3.0 and MariaDB 10.6.3 to 11.8.9):
 *
 * - integers and decimal numbers as the server sent them; floating numbers
 *   with an exponent (`1.5E0`), which makes them `DOUBLE` instead of
 *   `DECIMAL`;
 * - dates, date-times and times as typed literals (`DATE'2026-10-12'`,
 *   `TIMESTAMP'2026-10-12 09:32:00'`, `TIME'12:00:00'`). MySQL refuses a
 *   typed date whose month or day is zero under its default modes
 *   (`NO_ZERO_DATE`, `NO_ZERO_IN_DATE`): such a date is written as a string
 *   for MySQL, and its column becomes text;
 * - JSON cast for MySQL (`CAST('…' AS JSON)`), a string for MariaDB, which
 *   has no JSON type;
 * - bytes in hexadecimal (`X'FF001A'`) when the server sent them so (`0x…`,
 *   bytes that are not UTF-8), otherwise as a binary string
 *   (`_binary'abc'`); bits as a bit-value literal (`b'101'`);
 * - every other value as a string.
 *
 * SQLite has no typed literal of a date or a time, nor binary strings or bit
 * values (`docs/reference/SQL-COMPARISON.md`, section 6): dates, date-times and
 * times are written as strings, which it stores as such, and bytes and bits in
 * hexadecimal (`X'616263'`), read as a BLOB. Its decimal numbers come back as
 * `REAL`, the class a `NUMERIC` column gives them too.
 *
 * DuckDB gives a list, a structure or a map as the text of its
 * `CAST(… AS VARCHAR)` (`[1, 2]`, `{'a': 1}`, `{k=1}`), which it casts back
 * to the same value: they are written `CAST('[1, 2]' AS INTEGER[])`, with
 * the type of their column, nested types included
 * (`docs/reference/SQL-COMPARISON.md`, section 7). A union or a variant cast
 * back from its text loses its member or its type: they stay strings, and their
 * column becomes text. PostgreSQL reads back the text it gives every type: each
 * value of one of its results is cast from its text to the type of its column
 * (`'12.50'::numeric(10,2)`, `'{1,2}'::integer[]`, `NULL::date`), which
 * keeps the type and the value, bytes from their hexadecimal text
 * (`'\x616263'::bytea`), `X'…'` being a bit string there. A result of
 * another engine casts its floats, temporals, JSON, bytes and bits to the
 * type of their family (`CteCasts.types`), and writes the other values
 * as literals (`docs/reference/SQL-COMPARISON.md`, section 8, "CTE of a
 * result").
 *
 * ClickHouse casts the same way, and reads its rows from the table function
 * `VALUES` (`SELECT * FROM VALUES (…)`), its versions before 26 having no
 * statement `VALUES`. Its tuples, maps, variants and geometries stay texts
 * (`docs/reference/SQL-COMPARISON.md`, section 9, "CTE of a result").
 *
 * A value of a numeric column that does not read as a number is written as a
 * string, never as is. Strings double their quotes, and their backslashes
 * unless the `NO_BACKSLASH_ESCAPES` mode is active; names are quoted only
 * when needed (`quoteIfNeeded`).
 */

import { type CteCasts, type CteSyntax, FLAVORS } from '@/api/flavors'
import type { ColumnTypeInfo } from '@/api/generated/ColumnTypeInfo'
import type { Flavor } from '@/api/generated/Flavor'
import type { TypeFamily } from '@/api/generated/TypeFamily'
import type { Cell } from '@/api/querySession/state'

import { writeByChunks } from './chunks'
import { quoteIfNeeded } from '@/components/navigator/navigatorNodes'
import { type GridFrame, frameCell } from './resultGrid'

/**
 * Media type of the file.
 */
export const SQL_TYPE = 'application/sql;charset=utf-8'

/**
 * Name of the CTE.
 */
const NAME = 'ds'

/**
 * Number as a SQL literal reads it: sign, digits, decimal part, exponent.
 */
const NUMBER = /^[+-]?(\d+(\.\d*)?|\.\d+)([eE][+-]?\d+)?$/

/**
 * Exponent of a number.
 */
const EXPONENT = /[eE]/

/**
 * Date, or date-time, whose month or day is zero (`0000-00-00`,
 * `2026-10-00`).
 */
const ZERO_IN_DATE = /^\d{4}-(00-\d{2}|\d{2}-00)/

/**
 * Bytes as the connectors write them: `0x` and their uppercase
 * hexadecimal (`crates/connectors/src/columns.rs`, `hex`).
 */
const HEX_BYTES = /^0x((?:[0-9A-F]{2})*)$/

/**
 * Bits as the connectors write them: binary digits, as many as the width
 * of the type (`crates/connectors/src/columns.rs`, `bits`).
 */
const BITS = /^[01]+$/

/**
 * How a literal is written (`cteLiteral`): dialect and mode of the session.
 * The `IN` clause of a selection writes its values so too (`inClause.ts`).
 */
export interface LiteralOptions {
  /**
   * Dialect written (`FLAVORS`, `flavors.ts`).
   */
  flavor: Flavor
  /**
   * Flavor of the server the result comes from: the names of the types of
   * its columns are cast to in its own dialect only.
   */
  source: Flavor
  /**
   * Is the backslash an escape in strings (`NO_BACKSLASH_ESCAPES` mode
   * inactive)?
   */
  backslashEscapes: boolean
}

/**
 * How the CTE is written: dialect, modes of the session, layout.
 */
export interface CteOptions extends LiteralOptions {
  /**
   * Is the `ANSI_QUOTES` mode active? Names are then quoted with double
   * quotes, backticks otherwise.
   */
  ansiQuotes: boolean
  /**
   * Reserved words of the dialect, in capitals: a name that is one is
   * quoted.
   */
  reserved: ReadonlySet<string>
  /**
   * Does a name without quotes hold letters beyond ASCII in the dialect
   * (`LexicalRules.unicode_names`)?
   */
  unicodeNames: boolean
  /**
   * Width of an indentation level, in spaces.
   */
  indentSize: number
}

/**
 * String literal.
 *
 * @param text Text of the string.
 * @param backslashEscapes Is the backslash an escape in strings?
 */
export function cteString(text: string, backslashEscapes: boolean): string {
  const escaped = backslashEscapes ? text.replace(/\\/g, '\\\\').replace(/\0/g, '\\0') : text
  return `'${escaped.replace(/'/g, "''")}'`
}

/**
 * Bytes of a binary cell: those of its hexadecimal (`0x…`), or those of its
 * text in UTF-8 (a result saved before the connectors wrote every byte in
 * hexadecimal).
 *
 * @param cell Value of the cell.
 */
function cellBytes(cell: string): Uint8Array {
  const hex = HEX_BYTES.exec(cell)?.[1]
  return hex === undefined
    ? new TextEncoder().encode(cell)
    : Uint8Array.from(hex.match(/../g) ?? [], (pair) => parseInt(pair, 16))
}

/**
 * Binary digits of a `BIT` cell: the cell itself, or the bits of its bytes
 * (a result saved before the connectors wrote bits as digits).
 *
 * @param cell Value of the cell.
 */
function cellBits(cell: string): string {
  return BITS.test(cell)
    ? cell
    : [...cellBytes(cell)].map((byte) => byte.toString(2).padStart(8, '0')).join('')
}

/**
 * Bytes of binary digits, the first byte completed with zeros in front
 * (`100000000` gives `01 00`).
 *
 * @param bits Binary digits.
 */
function bitsBytes(bits: string): Uint8Array {
  const whole = bits.padStart(Math.ceil(bits.length / 8) * 8, '0')
  return Uint8Array.from(whole.match(/.{8}/g) ?? [], (byte) => parseInt(byte, 2))
}

/**
 * Bit-value literal of a `BIT` cell (`b'101'`), without its leading zeros.
 *
 * @param cell Value of the cell.
 */
function bitLiteral(cell: string): string {
  return `b'${cellBits(cell).replace(/^0+(?=.)/, '')}'`
}

/**
 * Hexadecimal literal of bytes (`X'616263'`).
 *
 * @param bytes Bytes to write.
 */
function hexLiteral(bytes: Uint8Array): string {
  const hex = [...bytes].map((byte) => byte.toString(16).padStart(2, '0')).join('')
  return `X'${hex.toUpperCase()}'`
}

/**
 * Syntax of the CTE of a flavor.
 *
 * @param flavor Flavor written.
 * @throws Error for a flavor whose CTE the interface does not write
 *     (`CTE_FLAVORS`): never asked, as the menus offer only the others.
 */
function cteSyntax(flavor: Flavor): CteSyntax {
  const syntax = FLAVORS[flavor].cte
  if (syntax === null) {
    throw new Error(`No CTE for the flavor ${flavor}`)
  }
  return syntax
}

/**
 * Literal of a `BIT` cell in a flavor: a bit value (`b'101'`), a string
 * cast to `BIT`, which keeps the width of the type
 * (`CAST('00000101' AS BIT)`, DuckDB), or the bytes in hexadecimal
 * (`X'05'`, SQLite, which has no bit fields).
 *
 * @param cell Value of the cell.
 * @param options How the literal is written.
 */
function bitsLiteral(cell: string, options: LiteralOptions): string {
  const syntax = cteSyntax(options.flavor)
  if (syntax.binaryStrings) {
    return bitLiteral(cell)
  }
  const bits = cellBits(cell)
  return syntax.castsBits ? `CAST('${bits}' AS BIT)` : hexLiteral(bitsBytes(bits))
}

/**
 * Literal of bytes: hexadecimal, or a binary string where the flavor reads
 * one (`_binary'abc'`).
 *
 * @param cell Value of the cell.
 * @param string The value as a string literal.
 * @param syntax Syntax of the CTE of the flavor written.
 */
function bytesLiteral(cell: string, string: string, syntax: CteSyntax): string {
  return HEX_BYTES.test(cell) || !syntax.binaryStrings
    ? hexLiteral(cellBytes(cell))
    : `_binary${string}`
}

/**
 * Literal of a value that keeps its own class (`FlavorSpec.valuesTyped`),
 * by its text: an integer as a number, bytes (`0x…`) in hexadecimal, any
 * other text as a string.
 *
 * @param cell Value of the cell.
 * @param string The value as a string literal.
 */
function classLiteral(cell: string, string: string): string {
  if (NUMBER.test(cell)) {
    return cell
  }
  return HEX_BYTES.test(cell) ? hexLiteral(cellBytes(cell)) : string
}

/**
 * Typed literal of a date, a date-time or a time; a string for a flavor
 * without such literals, and for MySQL when the month or the day of a date
 * is zero.
 *
 * @param keyword Type of the literal: `DATE`, `TIMESTAMP` or `TIME`.
 * @param cell Value of the cell.
 * @param options How the literal is written.
 */
function temporalLiteral(keyword: string, cell: string, options: LiteralOptions): string {
  const string = cteString(cell, options.backslashEscapes)
  const syntax = cteSyntax(options.flavor)
  if (!syntax.typedTemporals || (syntax.zeroDatesAsStrings && ZERO_IN_DATE.test(cell))) {
    return string
  }
  return `${keyword}${string}`
}

/**
 * Value cast from its text to a type (`'12.50'::numeric(10,2)`), for a
 * flavor that reads back its text (`CteSyntax.casts`); bytes from their
 * hexadecimal text (`'\x616263'::bytea`) or literal (`X'616263'::…`). A date whose month or day is zero,
 * of another engine, has no value there: it stays a string.
 *
 * @param cell Value, `null` for NULL.
 * @param family Family of the column's type, absent if unknown.
 * @param type Type cast to.
 * @param casts How the flavor casts its values.
 * @param options How the literal is written.
 */
function castLiteral(
  cell: Cell,
  family: TypeFamily | undefined,
  type: string,
  casts: CteCasts,
  options: LiteralOptions,
): string {
  if (cell === null) {
    return `NULL::${type}`
  }
  if ((family === 'date' || family === 'datetime') && ZERO_IN_DATE.test(cell)) {
    return cteString(cell, options.backslashEscapes)
  }
  if (family === 'binary' && !casts.hexText) {
    return `${hexLiteral(cellBytes(cell))}::${type}`
  }
  const text =
    family === 'binary'
      ? `\\x${[...cellBytes(cell)].map((byte) => byte.toString(16).padStart(2, '0')).join('')}`
      : cell
  return `${cteString(text, options.backslashEscapes)}::${type}`
}

/**
 * Literal of a value, of its column's type.
 *
 * @param cell Value, `null` for NULL.
 * @param family Family of the column's type, absent if unknown.
 * @param options How the literal is written.
 * @param typeName
 *     Name of the column's type in the dialect of the server
 *     (`ColumnTypeInfo.name`), for the cast of a list, a structure or a
 *     map; absent if unknown, the value then being a string.
 */
export function cteLiteral(
  cell: Cell,
  family: TypeFamily | undefined,
  options: LiteralOptions,
  typeName?: string,
): string {
  const syntax = cteSyntax(options.flavor)
  // The names of the types are those of the source's dialect.
  const ownType = options.source === options.flavor ? typeName : undefined
  const { casts } = syntax
  const staysText = family !== undefined && (casts?.texts.includes(family) ?? false)
  if (casts !== null && !staysText) {
    const type = ownType || (family === undefined ? undefined : casts.types[family])
    if (type && (cell !== null || ownType || casts.nullable)) {
      return castLiteral(cell, family, type, casts, options)
    }
  }
  if (cell === null) {
    return 'NULL'
  }
  const string = cteString(cell, options.backslashEscapes)
  if (staysText) {
    return string
  }
  switch (family) {
    case 'integer':
    case 'decimal':
    case 'year':
    // A boolean of SQLite is an integer, `1` or `0`; that of another engine
    // a word, `true`, `t`, which stays a string.
    case 'boolean':
      return NUMBER.test(cell) ? cell : string
    case 'float':
      if (!NUMBER.test(cell)) {
        return string
      }
      return EXPONENT.test(cell) ? cell : `${cell}E0`
    case 'date':
      return temporalLiteral('DATE', cell, options)
    case 'datetime':
      return temporalLiteral('TIMESTAMP', cell, options)
    case 'time':
      return temporalLiteral('TIME', cell, options)
    case 'json':
      return syntax.castsJson ? `CAST(${string} AS JSON)` : string
    case 'binary':
      return bytesLiteral(cell, string, syntax)
    case 'geometry':
      return FLAVORS[options.source].valuesTyped
        ? classLiteral(cell, string)
        : bytesLiteral(cell, string, syntax)
    case 'bit':
      return FLAVORS[options.source].valuesTyped
        ? classLiteral(cell, string)
        : bitsLiteral(cell, options)
    case 'list':
    case 'struct':
    case 'map':
      return syntax.castsNested && ownType ? `CAST(${string} AS ${ownType})` : string
    default:
      return string
  }
}

/**
 * CTE of a frame of the grid, written by chunks of rows (`chunks.ts`). The
 * frame holds at least one row, and every one of its cells is selected
 * (`frameIsFull`): `VALUES` needs a row, and an unselected cell has no
 * value to write.
 *
 * @param frame Rows and columns to write, in the displayed order.
 * @param rows Rows of the result.
 * @param columns Names of the columns.
 * @param types Type of each column; empty if unknown.
 * @param options How the CTE is written.
 * @returns The query, without its separator (`cteStatement`).
 */
export async function cteText(
  frame: GridFrame,
  rows: Cell[][],
  columns: string[],
  types: ColumnTypeInfo[],
  options: CteOptions,
): Promise<string> {
  const indent = ' '.repeat(options.indentSize)
  const names = frame.fields
    .map((field) =>
      quoteIfNeeded(
        columns[field] ?? '',
        options.ansiQuotes,
        options.reserved,
        options.unicodeNames,
      ),
    )
    .join(', ')
  const families = frame.fields.map((field) => types[field]?.family)
  const typeNames = frame.fields.map((field) => types[field]?.name)
  const { rowConstructor, valuesFunction } = cteSyntax(options.flavor)
  const row = rowConstructor ? 'ROW ' : ''
  const [opening, closing] = valuesFunction
    ? ['SELECT * FROM VALUES (', `${indent})\n`]
    : ['VALUES', '']
  const last = frame.rows.length - 1
  const lines = await writeByChunks(frame.rows.length, (index) => {
    const values = families.map((family, column) =>
      cteLiteral(frameCell(frame, rows, index, column) ?? null, family, options, typeNames[column]),
    )
    return `${indent}${indent}${row}(${values.join(', ')})${index < last ? ',' : ''}\n`
  })
  return [
    `WITH ${NAME} (${names}) AS (\n${indent}${opening}\n`,
    ...lines,
    `${closing})\nSELECT ALL ${names}\nFROM ${NAME}`,
  ].join('')
}

/**
 * CTE ended by its separator, alone on the last line: `;` in a file or the
 * clipboard, the separator in force at the end of the editor's text there.
 *
 * @param query CTE, without its separator (`cteText`).
 * @param delimiter Separator.
 */
export function cteStatement(query: string, delimiter: string): string {
  return `${query}\n${delimiter}`
}
