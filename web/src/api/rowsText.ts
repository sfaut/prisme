/**
 * Reading of the rows of a result in the JSON that the server writes: an
 * array of rows, each an array of texts and of `null`, without blanks.
 *
 * `JSON.parse` keeps one copy of each short text (up to 10 characters) in a
 * table of the engine, where the integers take places in a row, by their
 * value: once a column of numbers has filled a long stretch of it, each
 * other short text searches it step by step. In Chromium, 1 million rows of a
 * number, a text and a decimal took 22 s to parse, and take 0.3 s here
 * (`docs/reference/PERFORMANCES.md`, section 28). The texts are cut from the
 * message, which they keep in memory.
 */

import type { Cell } from './querySession/state'

/**
 * Codes of the characters that build the JSON of the rows.
 */
const QUOTE = 34
const COMMA = 44
const OPEN = 91
const BACKSLASH = 92
const CLOSE = 93
const N = 110

/**
 * Reads the rows written in `text`, from the bracket that opens them.
 *
 * @param text Text of the server.
 * @param start Place of the bracket.
 * @returns
 *     The rows, and the place after the bracket that closes them; `null` when
 *     the text has another form, left to `JSON.parse`.
 */
export function readRows(text: string, start: number): { rows: Cell[][]; end: number } | null {
  if (text.charCodeAt(start) !== OPEN) {
    return null
  }
  const rows: Cell[][] = []
  let at = start + 1
  if (text.charCodeAt(at) === CLOSE) {
    return { rows, end: at + 1 }
  }
  let last: Cell[] = []
  while (text.charCodeAt(at) === OPEN) {
    at++
    // A copy of the row before has the right size: a row filled cell by cell
    // would keep room for more.
    const row = last.slice()
    let count = 0
    for (;;) {
      const code = text.charCodeAt(at)
      if (code === QUOTE) {
        const from = at + 1
        let to = text.indexOf('"', from)
        let escaped = false
        // A quote after an odd number of backslashes belongs to the text.
        while (to > 0 && text.charCodeAt(to - 1) === BACKSLASH) {
          escaped = true
          let slashes = 1
          while (text.charCodeAt(to - 1 - slashes) === BACKSLASH) {
            slashes++
          }
          if (slashes % 2 === 0) {
            break
          }
          to = text.indexOf('"', to + 1)
        }
        if (to < 0) {
          return null
        }
        const value = text.slice(from, to)
        row[count++] =
          escaped || value.includes('\\') ? (JSON.parse(`"${value}"`) as string) : value
        at = to + 1
      } else if (code === N && text.startsWith('null', at)) {
        row[count++] = null
        at += 4
      } else if (code !== CLOSE || count > 0) {
        return null
      }
      const next = text.charCodeAt(at++)
      if (next === CLOSE) {
        break
      }
      if (next !== COMMA) {
        return null
      }
    }
    row.length = count
    last = row
    rows.push(row)
    const next = text.charCodeAt(at++)
    if (next === CLOSE) {
      return { rows, end: at }
    }
    if (next !== COMMA) {
      return null
    }
  }
  return null
}

/**
 * Rows of a text that holds them alone, the answer of a route.
 *
 * @param text Text of the server.
 */
export function parseRows(text: string): Cell[][] {
  const read = readRows(text, 0)
  return read !== null && read.end === text.length ? read.rows : (JSON.parse(text) as Cell[][])
}
