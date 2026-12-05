import { describe, expect, it } from 'vitest'

import { cteStatement } from '@/components/result/cte'
import { appendBlock, appendQueries } from '../queryAppend'

/**
 * End of a text whose last query has its separator `;`.
 */
const CLOSED = { delimiter: ';', open_end: null }

/**
 * Applies the changes to the text, from the last one, as the editor would.
 *
 * @param text Initial text.
 * @param changes Changes, in positions of the initial text.
 */
function applied(text: string, changes: { from: number; to?: number; insert: string }[]): string {
  return [...changes]
    .reverse()
    .reduce(
      (result, change) =>
        `${result.slice(0, change.from)}${change.insert}${result.slice(change.to ?? change.from)}`,
      text,
    )
}

describe('query appended after the last one', () => {
  it('goes after one empty line, with its separator, cursor on its start', () => {
    const appending = appendQueries('SELECT 1;\n', ['SELECT * FROM t'], CLOSED)
    expect(appending.text).toBe('SELECT 1;\n\nSELECT * FROM t;\n')
    expect(appending.text.slice(appending.start)).toBe('SELECT * FROM t;\n')
    expect(applied('SELECT 1;\n', appending.changes)).toBe(appending.text)
  })

  it('replaces the blanks at the end of the text with a single empty line', () => {
    expect(appendQueries('SELECT 1;\n\n\n   ', ['SELECT 2'], CLOSED).text).toBe(
      'SELECT 1;\n\nSELECT 2;\n',
    )
    expect(appendQueries('SELECT 1;', ['SELECT 2'], CLOSED).text).toBe('SELECT 1;\n\nSELECT 2;\n')
  })

  it('ends the last query with its missing separator, before its comment', () => {
    const text = 'SELECT 1 -- note'
    const appending = appendQueries(text, ['SELECT 2'], { delimiter: ';', open_end: 8 })
    expect(appending.text).toBe('SELECT 1; -- note\n\nSELECT 2;\n')
    expect(appending.text.slice(appending.start)).toBe('SELECT 2;\n')
    expect(applied(text, appending.changes)).toBe(appending.text)
  })

  it('takes the separator of the last DELIMITER command', () => {
    expect(
      appendQueries('DELIMITER //\nCALL p()//', ['SELECT 2'], { delimiter: '//', open_end: null })
        .text,
    ).toBe('DELIMITER //\nCALL p()//\n\nSELECT 2//\n')
  })

  it('keeps the comments at the end of the text, before the query', () => {
    expect(appendQueries('SELECT 1;\n-- to check\n', ['SELECT 2'], CLOSED).text).toBe(
      'SELECT 1;\n-- to check\n\nSELECT 2;\n',
    )
  })

  it('takes the place of a text made only of blanks', () => {
    expect(appendQueries('', ['SELECT 2'], CLOSED)).toEqual({
      changes: [{ from: 0, to: 0, insert: 'SELECT 2;\n' }],
      text: 'SELECT 2;\n',
      start: 0,
      end: 9,
    })
    expect(appendQueries('\n  \n', ['SELECT 2'], CLOSED).text).toBe('SELECT 2;\n')
  })
})

describe('queries appended after the last query', () => {
  it('go one per line, each with its separator, their block between start and end', () => {
    const appending = appendQueries('SELECT 1;', ['INSTALL excel', 'SELECT 2'], CLOSED)
    expect(appending.text).toBe('SELECT 1;\n\nINSTALL excel;\nSELECT 2;\n')
    expect(appending.text.slice(appending.start, appending.end)).toBe('INSTALL excel;\nSELECT 2;')
  })
})

describe('block appended after the last query', () => {
  it('goes on its own lines, the last query ended with its separator', () => {
    const text = 'SELECT 1 -- note'
    const block = '-- ALTER TABLE `t` DROP KEY `i`;\n-- ALTER TABLE `t` ADD KEY (c);'
    const appending = appendBlock(text, block, { delimiter: ';', open_end: 8 })
    expect(appending.text).toBe(`SELECT 1; -- note\n\n${block}\n`)
    expect(applied(text, appending.changes)).toBe(appending.text)
  })

  it('replaces a text made of blanks', () => {
    expect(appendBlock(' \n', '-- x;', CLOSED).text).toBe('-- x;\n')
  })

  it('ends a CTE with the separator in force, alone on its last line', () => {
    const cte = 'WITH ds (a) AS (\n    VALUES\n        (1)\n)\nSELECT ALL a\nFROM ds'
    const end = { delimiter: '//', open_end: null }
    const appending = appendBlock('DELIMITER //\nCALL p()//', cteStatement(cte, end.delimiter), end)
    expect(appending.text).toBe(`DELIMITER //\nCALL p()//\n\n${cte}\n//\n`)
  })
})
