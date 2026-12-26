import { describe, expect, it } from 'vitest'

import { parseMessage } from '../querySession'
import { parseRows, readRows } from '../rowsText'

describe('readRows', () => {
  it('reads the rows as JSON.parse does', () => {
    const cases = [
      [],
      [[]],
      [['1', null, 'a']],
      [['', 'null', ']],[[', ',']],
      [['a"b', 'a\\', '\\"', '\\\\', 'é\n\u0001😀'], [null], ['x', 'y', 'z']],
    ]
    for (const rows of cases) {
      const text = JSON.stringify(rows)
      expect(readRows(text, 0)).toEqual({ rows, end: text.length })
      expect(readRows(`x${text}y`, 1)?.end).toBe(text.length + 1)
    }
  })

  it('leaves any other form to JSON.parse', () => {
    for (const text of ['{}', '[1]', '[[1]]', '[["a" ]]', '[["a]]', '[["a"],]', '[["a",]]', '[']) {
      expect([text, readRows(text, 0)]).toEqual([text, null])
    }
    expect(parseRows('[ ["a"] ]')).toEqual([['a']])
    expect(() => parseRows('[["a"]]x')).toThrow(SyntaxError)
  })

  it('reads the messages that hold rows', () => {
    const message = { type: 'rows', query: 12, rows: [['1', null]] }
    expect(parseMessage(JSON.stringify(message))).toEqual(message)
    expect(parseMessage(`${JSON.stringify(message)}}`)).toBeNull()
  })
})
