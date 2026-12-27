/**
 * Group "Classes" of the menu of a level of numbers of the Pivoteur: its values as they are, or
 * put in classes, by their width or by their number, between two bounds. Each setting is a line
 * that shows its value, with its field in a submenu.
 */

import { ArrowDownToLine, ArrowUpToLine, ChartColumnBig, Hash, MoveHorizontal } from '@lucide/vue'

import type { PivotClasses } from '@/api/generated/PivotClasses'
import type { TypeFamily } from '@/api/generated/TypeFamily'
import type { MenuGroup, MenuItem } from '@/components/ui/menuItem'
import { i18n } from '@/i18n'
import { formatNumber } from '@/utils/format'

import {
  DEFAULT_CLASSES,
  hasClasses,
  isCount,
  isPlainNumber,
  isWidth,
  leavesRoom,
  MOST_CLASSES,
} from './config/classes'
import PivotNumberSubmenu from './PivotNumberSubmenu.vue'

const t = i18n.global.t

/**
 * Line of a setting that is a number.
 *
 * @param label Name of the setting.
 * @param icon Its icon.
 * @param number Its value, `undefined` without one.
 * @param props What its field accepts, and what it does with the number.
 */
function numberItem(
  label: string,
  icon: MenuItem['icon'],
  number: string | undefined,
  props: {
    refusal: (text: string) => string | undefined
    onChange: (number: string) => void
    placeholder?: string
    optional?: boolean
  },
): MenuItem {
  return {
    label,
    icon,
    value: number,
    panel: { component: PivotNumberSubmenu, props: { label, number, ...props } },
  }
}

/**
 * Group of the classes of a level, or nothing for a column that holds no numbers.
 *
 * @param family Family of the type of the column.
 * @param current Classes of the level, `undefined` for its values as they are.
 * @param change Gives the level other classes, or its values back.
 * @param more Lines after those of the classes (`emptyPeriodsItem`).
 */
export function classesGroup(
  family: TypeFamily | undefined,
  current: PivotClasses | undefined,
  change: (classes: PivotClasses | undefined) => void,
  more: MenuItem[] = [],
): MenuGroup[] {
  if (!hasClasses(family)) {
    return []
  }
  const { width, count, min, max } = current ?? {}
  const expected = t('pivot.form.number')
  const bounded = (low: string | undefined, high: string | undefined) =>
    leavesRoom(low, high) ? undefined : t('pivot.classes.no_room')
  const bounds = [
    numberItem(t('pivot.classes.min'), ArrowDownToLine, min, {
      optional: true,
      refusal: (text) => (isPlainNumber(text) ? bounded(text, max) : expected),
      onChange: (text) => change({ ...current, min: text === '' ? undefined : text }),
    }),
    numberItem(t('pivot.classes.max'), ArrowUpToLine, max, {
      optional: true,
      refusal: (text) => (isPlainNumber(text) ? bounded(min, text) : expected),
      onChange: (text) => change({ ...current, max: text === '' ? undefined : text }),
    }),
  ]
  return [
    {
      label: t('pivot.menu.classes'),
      items: [
        {
          label: t('pivot.classes.none'),
          icon: Hash,
          checked: current === undefined,
          onSelect: () => change(undefined),
        },
        numberItem(t('pivot.classes.count'), ChartColumnBig, count?.toString(), {
          placeholder: String(DEFAULT_CLASSES),
          refusal: (text) =>
            isCount(text)
              ? undefined
              : t('pivot.slice.refusal', { largest: formatNumber(MOST_CLASSES) }),
          onChange: (text) => change({ count: Number(text), min, max }),
        }),
        numberItem(t('pivot.classes.width'), MoveHorizontal, width, {
          placeholder: '10',
          refusal: (text) => (isWidth(text) ? undefined : t('pivot.classes.positive')),
          onChange: (text) => change({ width: text, min, max }),
        }),
        ...(current === undefined ? [] : [...bounds, ...more]),
      ],
    },
  ]
}
