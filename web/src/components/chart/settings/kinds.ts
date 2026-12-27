/**
 * Kinds of chart that the interface offers. A donut is a pie with a hole: one kind of Abscisse, two
 * for the reader, who looks for each by its name.
 */

import type { ChartSpec } from 'abscisse'
import {
  ChartBarDecreasing,
  ChartColumn,
  ChartColumnBig,
  ChartLine,
  ChartPie,
  Donut,
  Pentagon,
  Spline,
  Trophy,
} from '@lucide/vue'
import type { Component } from 'vue'

import { i18n } from '@/i18n'

const t = i18n.global.t

/**
 * Kinds that Abscisse draws and that the interface does not offer yet
 * (`docs/roadmaps/ABSCISSE-KINDS.md`, step 5).
 */
type AwaitedKind = 'gauge' | 'units' | 'heatmap'

/**
 * Kind of chart, as the reader chooses it.
 */
export type ChartKind = Exclude<ChartSpec['kind'], AwaitedKind> | 'donut'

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
]
