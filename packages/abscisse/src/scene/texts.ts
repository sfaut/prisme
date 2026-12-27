/**
 * Texts too long for their room: on several lines, or cut with an ellipsis.
 */

import type { TextMeasure } from './measure'

/**
 * Cuts a text that does not fit.
 *
 * @param text Text.
 * @param room Room, in pixels.
 * @param measure Measures a text.
 */
export function cut(text: string, room: number, measure: TextMeasure): string {
  if (measure(text) <= room) return text
  const characters = [...text]
  while (characters.length > 0 && measure(`${characters.join('')}…`) > room) characters.pop()
  return `${characters.join('').trimEnd()}…`
}

/**
 * Puts a text on several lines, between its words. A word longer than a line is cut.
 *
 * @param text Text.
 * @param room Width of a line, in pixels.
 * @param measure Measures a text.
 */
export function wrap(text: string, room: number, measure: TextMeasure): string[] {
  const lines: string[] = []
  for (const word of text.split(' ')) {
    const longer = `${lines.at(-1)} ${word}`
    if (lines.length > 0 && measure(longer) <= room) lines[lines.length - 1] = longer
    else lines.push(word)
  }
  return lines.map((line) => cut(line, room, measure))
}
