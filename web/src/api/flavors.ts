/**
 * Registry of the flavors of source: what the interface knows of each one.
 *
 * Each flavor declares here its name, what the editor reads beyond the
 * lexical rules of its dialect, and the syntax of the CTE that the interface
 * writes for it (also that of the `IN` clause of a selection), if it writes
 * one: only once its literals are measured
 * (`docs/reference/SQL-COMPARISON.md`). The components read this registry and
 * the capabilities of the source, and never test a flavor themselves: a new
 * flavor that forgets an entry is reported by the compiler
 * (`Record<Flavor, …>`). The colors of its badge come from the theme
 * (`ConnectionFlavorBadge.vue`).
 */

import type { Flavor } from './generated/Flavor'
import type { TypeFamily } from './generated/TypeFamily'

/**
 * Tokens of a flavor that the SQL editor reads (`sqlDialect.ts`), beyond the
 * lexical rules of its dialect: those of the dialects of
 * `@codemirror/lang-sql`.
 */
export interface EditorSyntax {
  /**
   * Characters of the operators.
   */
  operatorChars: string
  /**
   * Are the charset casts read (`_utf8'…'`, `N'…'`)?
   */
  charSetCasts: boolean
  /**
   * Are the bit values written `0b101` read?
   */
  unquotedBitLiterals: boolean
  /**
   * Characters that start a variable or a parameter (`@name`, `?`,
   * `:name`, `$name`).
   */
  specialVar: string
}

/**
 * How the values of a CTE are cast from their text.
 */
export interface CteCasts {
  /**
   * Type of the flavor each family of another flavor is cast to, the
   * families left out being written as literals. A result of the flavor
   * itself casts each value to the type of its column, by its name
   * (`'{1,2}'::integer[]`).
   */
  types: Partial<Record<TypeFamily, string>>
  /**
   * Families whose values stay texts even in a result of the flavor itself:
   * the cast refuses their text, or gives back another value.
   */
  texts: readonly TypeFamily[]
  /**
   * Are the types above cast from NULL (`NULL::date`)? A type that refuses
   * it leaves a bare `NULL` (ClickHouse).
   */
  nullable: boolean
  /**
   * Are bytes cast from their hexadecimal text (`'\x616263'::bytea`,
   * PostgreSQL), rather than from a literal (`X'616263'`)?
   */
  hexText: boolean
}

/**
 * How the CTE of a result (`cte.ts`) is written for a flavor.
 */
export interface CteSyntax {
  /**
   * Are the rows of `VALUES` written `ROW (…)` (MySQL), rather than `(…)`?
   */
  rowConstructor: boolean
  /**
   * Is a date whose month or day is zero written as a string, which the
   * server reads where a typed literal (`DATE '2024-00-00'`) is refused?
   */
  zeroDatesAsStrings: boolean
  /**
   * Is a JSON value cast (`CAST('…' AS JSON)`), the flavor having a JSON type
   * of its own?
   */
  castsJson: boolean
  /**
   * Are dates, date-times and times written as typed literals
   * (`DATE'2026-10-12'`), rather than as strings (SQLite, which has no such
   * literal)?
   */
  typedTemporals: boolean
  /**
   * Are bytes that read as UTF-8 written as binary strings (`_binary'abc'`),
   * and bits as bit values (`b'101'`), rather than in hexadecimal
   * (`X'616263'`, SQLite)?
   */
  binaryStrings: boolean
  /**
   * Are bits, without bit values, written as a string of binary digits cast
   * to `BIT` (`CAST('101' AS BIT)`, DuckDB), rather than in hexadecimal
   * (`X'05'`, SQLite, which has no bit fields)?
   */
  castsBits: boolean
  /**
   * Are lists, structures and maps cast from their text to the type of
   * their column (`CAST('[1, 2]' AS INTEGER[])`), rather than written as
   * strings? Only for a flavor that reads back the text it gives them.
   */
  castsNested: boolean
  /**
   * How every value is cast from its text (`'1.5'::double precision`), the
   * flavor reading back the text it gives each of its types (PostgreSQL,
   * ClickHouse); `null` for literals by family.
   */
  casts: CteCasts | null
  /**
   * Are the rows those of the table function `VALUES`
   * (`SELECT * FROM VALUES (…)`, ClickHouse), rather than those of the
   * statement?
   */
  valuesFunction: boolean
  /**
   * First version of the flavor that reads its CTE (major, minor, patch),
   * `null` when every supported version does.
   */
  readSince: [number, number, number] | null
}

/**
 * What the interface knows of a flavor.
 */
export interface FlavorSpec {
  /**
   * Name of the product, as the interface writes it.
   */
  name: string
  /**
   * Driver of Prisme for the flavor, named by the messages of its failures.
   */
  driver: string
  /**
   * Tokens that the SQL editor reads.
   */
  editor: EditorSyntax
  /**
   * Syntax of the CTE of a result, `null` while the interface writes none
   * for the flavor: its literals are not measured yet.
   */
  cte: CteSyntax | null
  /**
   * Does each value keep its own class, whatever the type declared for its
   * column (SQLite)? A value of a column of bits or of a geometry is then
   * written by its text, an integer as a number, bytes in hexadecimal, a
   * text as a string, never turned into bits or bytes.
   */
  valuesTyped: boolean
}

/**
 * Tokens of MySQL and MariaDB that the editor reads.
 */
const MYSQL_EDITOR: EditorSyntax = {
  operatorChars: '*+-%<>!=&|^',
  charSetCasts: true,
  unquotedBitLiterals: true,
  specialVar: '@?',
}

/**
 * Registry of the flavors.
 */
export const FLAVORS: Record<Flavor, FlavorSpec> = {
  mysql: {
    name: 'MySQL',
    driver: 'mysql_async',
    editor: MYSQL_EDITOR,
    valuesTyped: false,
    cte: {
      rowConstructor: true,
      zeroDatesAsStrings: true,
      castsJson: true,
      typedTemporals: true,
      binaryStrings: true,
      castsBits: false,
      castsNested: false,
      casts: null,
      valuesFunction: false,
      readSince: [8, 0, 19],
    },
  },
  mariadb: {
    name: 'MariaDB',
    driver: 'mysql_async',
    editor: MYSQL_EDITOR,
    valuesTyped: false,
    cte: {
      rowConstructor: false,
      zeroDatesAsStrings: false,
      castsJson: false,
      typedTemporals: true,
      binaryStrings: true,
      castsBits: false,
      castsNested: false,
      casts: null,
      valuesFunction: false,
      readSince: null,
    },
  },
  postgresql: {
    name: 'PostgreSQL',
    driver: 'postgres-protocol',
    // Operators of PostgreSQL (https://www.postgresql.org/docs/current/sql-syntax-lexical.html#SQL-SYNTAX-OPERATORS),
    // parameters `$1`.
    editor: {
      operatorChars: '+-*/<>=~!@#%^&|`?',
      charSetCasts: false,
      unquotedBitLiterals: false,
      specialVar: '$',
    },
    valuesTyped: false,
    // Measured (`docs/reference/SQL-COMPARISON.md`, section 8, "CTE of a
    // result"): the text of each value cast back to the type of its column
    // gives the same value, and the same type; `X'…'` being a bit string, bytes
    // are cast from their text (`'\x616263'::bytea`), and a decimal with an
    // exponent stays a `numeric`: floats are cast too.
    cte: {
      rowConstructor: false,
      zeroDatesAsStrings: true,
      castsJson: true,
      typedTemporals: true,
      binaryStrings: false,
      castsBits: false,
      castsNested: false,
      casts: {
        types: {
          float: 'double precision',
          date: 'date',
          datetime: 'timestamp',
          time: 'time',
          json: 'json',
          binary: 'bytea',
          bit: 'bit varying',
        },
        texts: [],
        nullable: true,
        hexText: true,
      },
      valuesFunction: false,
      readSince: null,
    },
  },
  clickhouse: {
    name: 'ClickHouse',
    driver: 'reqwest',
    // Operators of ClickHouse (https://clickhouse.com/docs/sql-reference/operators),
    // the ternary `? :` and the lambdas `->` included.
    editor: {
      operatorChars: '*+-%<>!=/|?:',
      charSetCasts: false,
      unquotedBitLiterals: true,
      specialVar: '',
    },
    valuesTyped: false,
    // Measured (`docs/reference/SQL-COMPARISON.md`, section 9, "CTE of a
    // result"): the text of each value cast back to the type of its column
    // gives the same value and the same type, but for a map, which refuses it,
    // a variant, which may change its member, and a tuple or a point, spread
    // over the columns when it is alone in a row. A bare number beyond 64 bits
    // or with decimals becomes a `Float64`: those of another engine are cast,
    // to types that are not `Nullable`, which would turn a value out of
    // their range into NULL without an error.
    cte: {
      rowConstructor: false,
      zeroDatesAsStrings: true,
      castsJson: false,
      typedTemporals: false,
      binaryStrings: false,
      castsBits: false,
      castsNested: false,
      casts: {
        types: {
          integer: 'Int256',
          decimal: 'Decimal(76, 38)',
          float: 'Float64',
          date: 'Date32',
          datetime: 'DateTime64(6)',
        },
        texts: ['struct', 'map', 'variant', 'geometry'],
        nullable: false,
        hexText: false,
      },
      valuesFunction: true,
      readSince: null,
    },
  },
  sqlite: {
    name: 'SQLite',
    driver: 'rusqlite',
    editor: {
      operatorChars: '*+-%<>!=&|/~',
      charSetCasts: false,
      unquotedBitLiterals: false,
      specialVar: '@:?$',
    },
    valuesTyped: true,
    cte: {
      rowConstructor: false,
      zeroDatesAsStrings: false,
      castsJson: false,
      typedTemporals: false,
      binaryStrings: false,
      castsBits: false,
      castsNested: false,
      casts: null,
      valuesFunction: false,
      readSince: null,
    },
  },
  duckdb: {
    name: 'DuckDB',
    driver: 'duckdb',
    editor: {
      operatorChars: '*+-/%<>!=&|^~@',
      charSetCasts: false,
      unquotedBitLiterals: false,
      specialVar: '$?',
    },
    valuesTyped: false,
    // Measured (`docs/reference/SQL-COMPARISON.md`, section 7): rows in
    // `VALUES (…)`, typed temporal literals, a type `JSON`, bytes in `X'…'`
    // only, bits read back from their digits (section 7, "Through
    // `duckdb-neo`"); the text of a list, a structure or a map cast back to its
    // type gives the same value.
    cte: {
      rowConstructor: false,
      zeroDatesAsStrings: false,
      castsJson: true,
      typedTemporals: true,
      binaryStrings: false,
      castsBits: true,
      castsNested: true,
      casts: null,
      valuesFunction: false,
      readSince: null,
    },
  },
}

/**
 * Every flavor, in the order of the registry.
 */
export const ALL_FLAVORS = Object.keys(FLAVORS) as Flavor[]

/**
 * The flavors whose CTE the interface writes, in the order of the registry.
 */
export const CTE_FLAVORS = ALL_FLAVORS.filter((flavor) => FLAVORS[flavor].cte !== null)

/**
 * Name and version of a server: `MariaDB 10.11.11-MariaDB`, `MySQL 8.4.11`.
 *
 * @param flavor Flavor of the server.
 * @param version Raw result of `SELECT VERSION()`, `null` if unknown.
 */
export function serverName(flavor: Flavor, version: string | null): string {
  const name = FLAVORS[flavor].name
  return version === null ? name : `${name} ${version}`
}
