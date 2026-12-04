import { describe, expect, it } from 'vitest'

import { fileReading, fileStem } from '../fileReading'

describe('fileReading', () => {
  it('reads a file by its path on DuckDB, an Excel file too', () => {
    const parquet = { path: "D:\\data\\ventes d'été.parquet", format: 'parquet' as const }
    expect(fileReading('duckdb', { ...parquet, missingExtension: null })).toEqual([
      "SELECT ALL * FROM 'D:\\data\\ventes d''été.parquet'",
    ])
    expect(
      fileReading('duckdb', {
        path: 'D:\\data\\budget.xlsx',
        format: 'excel',
        missingExtension: 'excel',
      }),
    ).toEqual(["SELECT ALL * FROM 'D:\\data\\budget.xlsx'"])
  })

  it('reads a CSV file through a temporary table on SQLite', () => {
    expect(
      fileReading('sqlite', {
        path: 'D:\\data\\ventes.csv',
        format: 'csv',
        missingExtension: null,
      }),
    ).toEqual([
      'CREATE VIRTUAL TABLE IF NOT EXISTS temp."ventes" USING csv(filename = \'D:\\data\\ventes.csv\', header = yes)',
      'SELECT ALL * FROM temp."ventes"',
    ])
    expect(
      fileReading('sqlite', { path: '/data/prix.TSV', format: 'csv', missingExtension: null })[0],
    ).toBe(
      "CREATE VIRTUAL TABLE IF NOT EXISTS temp.\"prix\" USING csv(filename = '/data/prix.TSV', header = yes, delimiter = '\\t')",
    )
  })

  it('names a file without its folder nor its extension', () => {
    expect(fileStem('D:\\data\\ventes.2026.csv')).toBe('ventes.2026')
    expect(fileStem('/data/.env')).toBe('.env')
  })
})
