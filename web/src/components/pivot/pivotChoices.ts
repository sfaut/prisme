/**
 * Choices the menus of the elements of the Pivoteur share, with their icon (`PivotSections.vue`,
 * `pivotMenus.ts`, `pivotFilterMenu.ts`): aggregates, precisions, conditions of a filter, display of
 * a measure as a share of a total and its digits, usual separators of a `GROUP_CONCAT`.
 */

import {
  ArrowDownToLine,
  ArrowRightToLine,
  ArrowUpToLine,
  Asterisk,
  Atom,
  Calendar,
  Calendar1,
  CalendarClock,
  CalendarDays,
  CalendarFold,
  CalendarMinus2,
  CalendarRange,
  ChevronLeft,
  ChevronRight,
  ChevronsLeft,
  ChevronsRight,
  Circle,
  CircleDot,
  Clock,
  Clock3,
  Columns3,
  Combine,
  CornerDownLeft,
  DecimalsArrowRight,
  Divide,
  Equal,
  EqualNot,
  FingerprintPattern,
  FoldHorizontal,
  Hash,
  History,
  Hourglass,
  Landmark,
  ListChecks,
  ListX,
  Rows3,
  Sigma,
  SquareDivide,
  SquareSigma,
  TextCursorInput,
  Timer,
  UnfoldHorizontal,
} from '@lucide/vue'
import type { Component } from 'vue'

import type { PivotShare } from '@/api/generated/PivotShare'

import type { PivotCondition } from './pivotConfig'
import { i18n } from '@/i18n'
import type { PrecisionKey } from './config/precisions'
import type { PivotMeasure } from './pivotEngine'

const t = i18n.global.t

/**
 * Aggregates a measure can take, with their icon.
 */
export const AGGREGATES: { aggregate: PivotMeasure['aggregate']; icon: Component }[] = [
  { aggregate: 'count_star', icon: Asterisk },
  { aggregate: 'count', icon: Hash },
  { aggregate: 'count_distinct', icon: FingerprintPattern },
  { aggregate: 'sum', icon: Sigma },
  { aggregate: 'sum_distinct', icon: SquareSigma },
  { aggregate: 'avg', icon: Divide },
  { aggregate: 'avg_distinct', icon: SquareDivide },
  { aggregate: 'min', icon: ArrowDownToLine },
  { aggregate: 'max', icon: ArrowUpToLine },
  { aggregate: 'group_concat', icon: Combine },
]

/**
 * Icon of each precision.
 */
export const PRECISION_ICONS: Record<PrecisionKey, Component> = {
  century: Landmark,
  decade: History,
  year: Calendar,
  half: CalendarMinus2,
  quarter: CalendarRange,
  month: CalendarDays,
  week: CalendarFold,
  date: Calendar1,
  timestamp: CalendarClock,
  hour: Clock3,
  minute: Clock,
  second: Timer,
  millisecond: Hourglass,
  microsecond: Atom,
}

/**
 * Conditions of a filter, with their icon. A filter on a measure has no list.
 */
export const CONDITIONS: { condition: PivotCondition; label: () => string; icon: Component }[] = [
  { condition: 'in_list', label: () => t('pivot.condition.in_list'), icon: ListChecks },
  { condition: 'not_in_list', label: () => t('pivot.condition.not_in_list'), icon: ListX },
  { condition: 'equal', label: () => t('pivot.condition.equal'), icon: Equal },
  { condition: 'not_equal', label: () => t('pivot.condition.not_equal'), icon: EqualNot },
  { condition: 'less', label: () => t('pivot.condition.less'), icon: ChevronLeft },
  {
    condition: 'less_or_equal',
    label: () => t('pivot.condition.less_or_equal'),
    icon: ChevronsLeft,
  },
  { condition: 'greater', label: () => t('pivot.condition.greater'), icon: ChevronRight },
  {
    condition: 'greater_or_equal',
    label: () => t('pivot.condition.greater_or_equal'),
    icon: ChevronsRight,
  },
  { condition: 'between', label: () => t('pivot.condition.between'), icon: FoldHorizontal },
  {
    condition: 'not_between',
    label: () => t('pivot.condition.not_between'),
    icon: UnfoldHorizontal,
  },
  { condition: 'is_null', label: () => t('pivot.condition.is_null'), icon: Circle },
  { condition: 'is_not_null', label: () => t('pivot.condition.is_not_null'), icon: CircleDot },
]

/**
 * How a count, a sum or an average shows its values, with their icon: as they are (`null`), or as
 * the share of the total of their line or of their column.
 */
export const SHOW_AS: { of: PivotShare['of'] | null; label: () => string; icon: Component }[] = [
  { of: null, label: () => t('pivot.show_as.value'), icon: Equal },
  { of: 'row', label: () => t('pivot.show_as.row'), icon: Rows3 },
  { of: 'column', label: () => t('pivot.show_as.column'), icon: Columns3 },
]

/**
 * Digits after the point a share can take, 0 by default.
 */
export const SHARE_DECIMALS = [0, 1, 2, 3, 4, 5, 6]

/**
 * Icon of the choices of the digits of a share.
 */
export const DECIMALS_ICON: Component = DecimalsArrowRight

/**
 * Usual separators of a `GROUP_CONCAT`, offered beside its field, with their icon.
 */
export const SEPARATORS: { separator: string; label: () => string; icon: Component }[] = [
  { separator: ', ', label: () => t('pivot.separator.comma'), icon: TextCursorInput },
  { separator: '; ', label: () => t('pivot.separator.semicolon'), icon: TextCursorInput },
  { separator: ' | ', label: () => t('pivot.separator.bar'), icon: TextCursorInput },
  { separator: '\r\n', label: () => t('pivot.separator.crlf'), icon: CornerDownLeft },
  { separator: '\n', label: () => t('pivot.separator.lf'), icon: CornerDownLeft },
  { separator: '\t', label: () => t('pivot.separator.tab'), icon: ArrowRightToLine },
]
