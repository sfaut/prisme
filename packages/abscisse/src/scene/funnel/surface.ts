/**
 * Reading of a funnel: a step, its figure, and its shares of the first step and of the one before.
 */

import { boxSurface } from '../boxes'
import type { Setting } from '../setting'
import type { Surface } from '../surface'
import type { Step } from './steps'

/**
 * Makes a funnel readable.
 *
 * @param funnel Steps drawn.
 * @param setting Settings and texts.
 */
export function funnelSurface(funnel: readonly Step[], setting: Setting): Surface {
  const { spec, format, describe } = setting
  const { field = '', label = field } = spec.y[0] ?? {}
  const first = funnel[0]?.name ?? ''
  const row = (name: string, value: string, color = '') => ({
    name,
    value,
    color,
    share: '',
    pointed: false,
  })
  const part = (name: string, share: number | null) =>
    share === null
      ? []
      : [row(describe({ code: 'share-of', values: { name } }), format(share, field, 'share'))]
  return boxSurface(
    funnel,
    [...funnel.keys()],
    ({ name, value, color, ofFirst, ofPrevious, previous }) => ({
      title: name,
      rows: [
        row(label, format(value, field, 'tooltip'), color),
        ...part(first, ofFirst),
        // The second step has the first one before it.
        ...(funnel[1]?.name === name ? [] : part(previous, ofPrevious)),
      ],
      total: null,
      more: 0,
    }),
    setting,
    spec.direction === 'horizontal' ? 'horizontal' : 'vertical',
  )
}
