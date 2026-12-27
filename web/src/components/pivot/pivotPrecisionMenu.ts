/**
 * Group "Précision" of the menu of an element of the Pivoteur: what a level, a measure or a filter
 * keeps of the dates of its column. The periods of the calendar are its choices; a free slice, a
 * part of the date and the periods without a row each have a submenu, and show their value.
 */

import {
  Binary,
  CalendarOff,
  CalendarSearch,
  CircleSlash2,
  EyeOff,
  Hash,
  SquareSplitHorizontal,
} from '@lucide/vue'

import type { MenuGroup, MenuItem } from '@/components/ui/menuItem'
import type { TypeFamily } from '@/api/generated/TypeFamily'

import { i18n } from '@/i18n'
import {
  isPart,
  partChoices,
  precisionChoices,
  precisionLabel,
  sliceUnits,
} from './config/precisions'
import { readSlice, sliceOf, type DateSlice } from './config/slices'
import { PRECISION_ICONS } from './pivotChoices'
import type { DatePrecision, PivotEmptyPeriods } from './pivotConfig'
import PivotNumberSubmenu from './PivotNumberSubmenu.vue'
import PivotSliceSubmenu from './PivotSliceSubmenu.vue'

const t = i18n.global.t

/**
 * Group of the precisions of the dates of a column, the current one checked.
 *
 * @param family Family of the type of the column.
 * @param current Precision of the element.
 * @param change Gives the element another precision.
 * @param more Lines after those of the precision (`emptyPeriodsItem`).
 * @returns The group alone, or nothing for a column that holds no dates.
 */
export function precisionGroup(
  family: TypeFamily | undefined,
  current: DatePrecision,
  change: (precision: DatePrecision) => void,
  more: MenuItem[] = [],
): MenuGroup[] {
  const periods = precisionChoices(family).map(({ precision, key, label }): MenuItem => ({
    label,
    icon: PRECISION_ICONS[key],
    checked: precision === current,
    onSelect: () => change(precision),
  }))
  if (periods.length === 0) {
    return []
  }
  const slice = readSlice(current)
  const label = (precision: DatePrecision) =>
    precision === 'none' ? undefined : precisionLabel(precision)
  return [
    {
      label: t('pivot.menu.precision'),
      items: [
        ...periods,
        {
          label: t('pivot.menu.slice'),
          icon: SquareSplitHorizontal,
          value: slice === null ? undefined : label(current),
          panel: {
            component: PivotSliceSubmenu,
            props: {
              slice,
              units: sliceUnits(family),
              onChange: (next: DateSlice) => change(sliceOf(next)),
            },
          },
        },
        {
          label: t('pivot.menu.part'),
          icon: CalendarSearch,
          value: isPart(current) ? label(current) : undefined,
          groups: [
            {
              label: t('pivot.menu.part'),
              items: partChoices(family).map((part) => ({
                label: part.label,
                icon: CalendarSearch,
                checked: part.precision === current,
                onSelect: () => change(part.precision),
              })),
            },
          ],
        },
        ...more,
      ],
    },
  ]
}

/**
 * Line of the periods of a level that hold no row, with its submenu: left out, or shown with the
 * value of each measure on no row, NULL, or a number.
 *
 * @param empty Value of these periods, `undefined` when they are left out.
 * @param change Gives them another value, or leaves them out.
 * @param label Name of the line: that of the periods, or of the classes.
 */
export function emptyPeriodsItem(
  empty: PivotEmptyPeriods | undefined,
  change: (empty: PivotEmptyPeriods | undefined) => void,
  label = t('pivot.menu.empty_periods'),
): MenuItem {
  const number = typeof empty === 'object' ? empty.number : undefined
  const choices = [
    { value: undefined, label: t('pivot.empty.hidden'), icon: EyeOff },
    { value: 'default', label: t('pivot.empty.default'), icon: Hash },
    { value: 'null', label: 'NULL', icon: CircleSlash2 },
  ] as const
  return {
    label,
    icon: CalendarOff,
    value: number ?? choices.find(({ value }) => value === empty)?.label,
    groups: [
      {
        label,
        items: [
          ...choices.map(({ value, label: text, icon }) => ({
            label: text,
            icon,
            checked: value === empty,
            onSelect: () => change(value),
          })),
          {
            label: t('pivot.empty.number'),
            icon: Binary,
            value: number,
            panel: {
              component: PivotNumberSubmenu,
              props: {
                label: t('pivot.empty.number'),
                number,
                onChange: (next: string) => change({ number: next }),
              },
            },
          },
        ],
      },
    ],
  }
}
