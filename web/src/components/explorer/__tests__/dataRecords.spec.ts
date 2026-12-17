import { describe, expect, it } from 'vitest'

import { recordsText, sameRecords } from '../dataRecords'

describe('text of the rows', () => {
  it('puts each row under its separator, one cell a line, NULL written out', () => {
    expect(
      recordsText([
        { row: 1, fields: [{ column: 'name', value: 'Ada\nLovelace' }] },
        {
          row: 2,
          fields: [
            { column: 'name', value: null },
            { column: 'city', value: '' },
          ],
        },
      ]),
    ).toBe(
      [
        '******** Ligne No 1 ********',
        'name: Ada',
        'Lovelace',
        '******** Ligne No 2 ********',
        'name: NULL',
        'city: ',
      ].join('\n'),
    )
  })
})

describe('same rows', () => {
  it('compares the rows cell by cell, NULL apart from the text NULL', () => {
    const rows = [{ row: 1, fields: [{ column: 'name', value: null }] }]
    expect(sameRecords(rows, [{ row: 1, fields: [{ column: 'name', value: null }] }])).toBe(true)
    expect(sameRecords(rows, [{ row: 1, fields: [{ column: 'name', value: 'NULL' }] }])).toBe(false)
    expect(sameRecords(rows, [{ row: 2, fields: [{ column: 'name', value: null }] }])).toBe(false)
    expect(sameRecords(rows, [])).toBe(false)
  })
})
