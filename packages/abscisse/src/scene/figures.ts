/**
 * What a chart draws, ready to be placed: each family of kinds prepares the table in a form of its
 * own.
 */

import type { ValueFormat } from '../contracts/chart'
import type { ChartTable } from '../contracts/data'
import type { ChartSpec } from '../contracts/spec'
import { type SankeyModel, graphOf } from './sankey/graph'
import { type Model, modelOfOne } from './model'
import { type PieModel, treeOf } from './pie/tree'
import { type RankingModel, rankingOf } from './ranking/standings'

/**
 * Figures of a chart: along an axis, as slices, as flows, or as ranks.
 */
export type Figures = Model | PieModel | SankeyModel | RankingModel

/**
 * Prepares the answer of a source.
 *
 * @param table Answer, checked.
 * @param spec What to draw.
 * @param format Writes a value: the names of the series are shown by it.
 * @throws ChartError When the figures cannot be drawn so.
 */
export function figuresOf(table: ChartTable, spec: ChartSpec, format: ValueFormat): Figures {
  if (spec.kind === 'pie') return treeOf(table, spec)
  if (spec.kind === 'sankey') return graphOf(table, spec)
  return spec.kind === 'ranking' ? rankingOf(table, spec, format) : modelOfOne(table, spec, format)
}

/**
 * Whether there is nothing to draw: no value of X, no figure, no slice or no flow.
 *
 * @param figures Figures.
 */
export function isEmpty(figures: Figures): boolean {
  if ('root' in figures) return figures.root.children.length === 0
  if ('flows' in figures) return figures.flows.length === 0
  if ('ranks' in figures) return isEmpty(figures.figures)
  const { x, series } = figures
  return x.length === 0 || series.every(({ values }) => values.every((value) => value === null))
}
