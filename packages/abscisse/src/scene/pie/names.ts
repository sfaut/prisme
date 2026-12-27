/**
 * Texts of the slices: their names, and what their labels say.
 */

import { writerOf } from '../kinds'
import type { Setting } from '../setting'
import { cut } from '../texts'
import { type Node, OTHERS } from './tree'

/**
 * Name of a slice.
 *
 * @param node Slice.
 * @param setting Texts.
 */
export function sliceNameOf(
  { key, dimension, children }: Node,
  { format, describe }: Pick<Setting, 'format' | 'describe'>,
): string {
  if (key === OTHERS) return describe({ code: 'others', values: { count: children.length } })
  return key === null ? '—' : writerOf(format, dimension, 'label')(key)
}

/**
 * Share of a slice, written.
 *
 * @param part Slice.
 * @param whole What it is a share of.
 * @param setting Texts.
 */
export function shareOf(part: number, whole: number, { spec, format }: Setting): string {
  return format(whole > 0 ? (100 * part) / whole : 0, spec.y[0]?.field ?? '', 'share')
}

/**
 * Text of a label: the name, the value, the share, as the settings ask. Without the room for all,
 * it loses the last ones, then the end of its name.
 *
 * @param node Slice.
 * @param whole Value of the whole circle.
 * @param room Room of the text, in pixels.
 * @param setting Settings and texts.
 */
export function labelOf(node: Node, whole: number, room: number, setting: Setting): string {
  const { spec, options, format, measure } = setting
  const write = {
    name: () => sliceNameOf(node, setting),
    value: () => format(node.value, spec.y[0]?.field ?? '', 'label'),
    share: () => shareOf(node.value, whole, setting),
  }
  const parts = [...new Set(options.pie.labelContent)].map((part) => write[part]())
  while (parts.length > 1 && measure(parts.join(' ')) > room) parts.pop()
  return cut(parts.join(' '), room, measure)
}
