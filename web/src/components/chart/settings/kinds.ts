/**
 * Kinds of chart that the interface offers. A donut is a pie with a hole, radial bars are a gauge
 * with several rings, a waffle is a grid of units, a calendar is a heatmap of days: one kind of
 * Abscisse each time, two for the reader, who looks for each by its name.
 */

import type { ChartSpec } from 'abscisse'
import {
  CalendarDays,
  ChartBarDecreasing,
  ChartColumn,
  ChartColumnBig,
  ChartLine,
  ChartPie,
  Donut,
  Flame,
  Gauge,
  Grid3x3,
  Grip,
  Pentagon,
  Rainbow,
  Spline,
  Trophy,
} from '@lucide/vue'
import type { Component } from 'vue'

import { i18n } from '@/i18n'

const t = i18n.global.t

/**
 * Kind of chart, as the reader chooses it.
 */
export type ChartKind = ChartSpec['kind'] | 'donut' | 'radial' | 'waffle' | 'calendar'

/**
 * Every kind, in the order of the choice, with its icon and its name.
 */
export const KINDS: readonly { value: ChartKind; icon: Component; label: () => string }[] = [
  { value: 'lines', icon: ChartLine, label: () => t('chart.kind.lines') },
  { value: 'bars', icon: ChartColumn, label: () => t('chart.kind.bars') },
  { value: 'pie', icon: ChartPie, label: () => t('chart.kind.pie') },
  { value: 'donut', icon: Donut, label: () => t('chart.kind.donut') },
  { value: 'histogram', icon: ChartColumnBig, label: () => t('chart.kind.histogram') },
  { value: 'flows', icon: Spline, label: () => t('chart.kind.flows') },
  { value: 'ranks', icon: Trophy, label: () => t('chart.kind.ranks') },
  { value: 'radar', icon: Pentagon, label: () => t('chart.kind.radar') },
  { value: 'funnel', icon: ChartBarDecreasing, label: () => t('chart.kind.funnel') },
  { value: 'gauge', icon: Gauge, label: () => t('chart.kind.gauge') },
  { value: 'radial', icon: Rainbow, label: () => t('chart.kind.radial') },
  { value: 'units', icon: Grip, label: () => t('chart.kind.units') },
  { value: 'waffle', icon: Grid3x3, label: () => t('chart.kind.waffle') },
  { value: 'heatmap', icon: Flame, label: () => t('chart.kind.heatmap') },
  { value: 'calendar', icon: CalendarDays, label: () => t('chart.kind.calendar') },
]

/**
 * Kind of Abscisse that draws each kind of the interface, where their names differ.
 */
const DRAWN_AS: Partial<Record<ChartKind, ChartSpec['kind']>> = {
  donut: 'pie',
  radial: 'gauge',
  waffle: 'units',
  calendar: 'heatmap',
}

/**
 * Kind of Abscisse that draws a kind.
 *
 * @param kind Kind chosen.
 */
export function drawnAs(kind: ChartKind): ChartSpec['kind'] {
  return DRAWN_AS[kind] ?? (kind as ChartSpec['kind'])
}
