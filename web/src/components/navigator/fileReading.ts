/**
 * Reading of a file of an allowed folder, written from the object navigator
 * as that of a table (`selectAllQuery`), in the dialect of its engine
 * (`docs/TODO-DUCKDB.md`, decision 50):
 *
 * - DuckDB reads a file by its path, its reader chosen by the extension of
 *   its name: `SELECT ALL * FROM 'D:\data\ventes.parquet'`; an Excel file
 *   needs the extension `excel`, which its instance loads when it opens
 *   (decision 52);
 * - SQLite reads a CSV file through a virtual table of its module `csv`, all
 *   its values as text: `CREATE VIRTUAL TABLE IF NOT EXISTS temp."ventes"
 *   USING csv(filename = '…', header = yes)`, its delimiter `'\t'` for a
 *   `.tsv` file, then `SELECT ALL * FROM temp."ventes"` (switch of
 *   `CREATE TEMPORARY TABLE`). The table is named after the file, and kept
 *   for the next readings of the session.
 */

import type { Flavor } from '@/api/generated/Flavor'

import { type NavigatorFile, quoteIdentifier } from './navigatorNodes'

/**
 * A string of SQL: the text between single quotes, each one doubled.
 *
 * @param text Text of the string.
 */
function sqlString(text: string): string {
  return `'${text.replaceAll("'", "''")}'`
}

/**
 * Name of a file without its folder nor its extension.
 *
 * @param path Absolute path of the file.
 */
export function fileStem(path: string): string {
  const name = path.split(/[\\/]/).pop() ?? path
  const dot = name.lastIndexOf('.')
  return dot > 0 ? name.slice(0, dot) : name
}

/**
 * Statements that read a file, in their order, without their separator.
 *
 * @param flavor Flavor of the source of the file.
 * @param file File to read.
 */
export function fileReading(flavor: Flavor, file: NavigatorFile): string[] {
  if (flavor === 'sqlite') {
    const table = `temp.${quoteIdentifier(fileStem(file.path), true)}`
    const tsv = /\.tsv$/i.test(file.path) ? ", delimiter = '\\t'" : ''
    return [
      `CREATE VIRTUAL TABLE IF NOT EXISTS ${table} USING csv(filename = ${sqlString(file.path)}, header = yes${tsv})`,
      `SELECT ALL * FROM ${table}`,
    ]
  }
  return [`SELECT ALL * FROM ${sqlString(file.path)}`]
}
