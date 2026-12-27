/**
 * Bottom and top of every point: the figures as they are, or added up from one series to the next,
 * in values or in % of the total. This is also where a missing figure is told from a true 0.
 */

import type { Setting } from './setting'
import type { ChartSpec } from '../contracts/spec'
import { ChartError } from '../messages'
import type { CompleteOptions } from '../settings/schema'
import type { Model, Series } from './model'

/**
 * A series once added to those under it.
 */
export interface Layer {
  /**
   * Where the area of each point starts.
   */
  base: number[]

  /**
   * Where each point stands, `null` where nothing is drawn.
   */
  top: (number | null)[]
}

/**
 * What the settings do of a missing figure.
 */
export type Missing = CompleteOptions['line']['missing']

/**
 * What the settings of a kind along an axis do of a missing figure: only a line goes on.
 *
 * @param setting Kind and settings.
 */
export function missingIn({ spec, options }: Pick<Setting, 'spec' | 'options'>): Missing {
  return spec.kind === 'line' ? options.line.missing : 'cut'
}

/**
 * Figure drawn at a place: the periods that the provider added hold no data, whatever figure the
 * table shows for them.
 *
 * @param series Series.
 * @param place Place on X.
 * @param missing What the settings do of a missing figure.
 */
export function figureAt(series: Series, place: number, missing: Missing): number | null {
  const figure = series.absent[place] === true ? null : (series.values[place] ?? null)
  return figure === null && missing === 'zero' ? 0 : figure
}

/**
 * Places the figures of every series.
 *
 * @param model Figures.
 * @param stack How the series are added up, `undefined` when they are not.
 * @param missing What the settings do of a missing figure.
 * @throws ChartError When a share would be negative.
 */
export function layersOf(model: Model, stack: ChartSpec['stack'], missing: Missing): Layer[] {
  if (stack === undefined) {
    return model.series.map((series) => ({
      base: model.x.map(() => 0),
      top: model.x.map((_, place) => figureAt(series, place, missing)),
    }))
  }
  const layers = model.series.map((): Layer => ({ base: [], top: [] }))
  model.x.forEach((x, place) => {
    const figures = model.series.map((series) => figureAt(series, place, missing))
    const empty = figures.every((figure) => figure === null)
    const total = figures.reduce<number>((sum, figure) => sum + (figure ?? 0), 0)
    if (stack === 'share' && figures.some((figure) => figure !== null && figure < 0)) {
      throw new ChartError('share-negative', { x: String(x ?? '—') })
    }
    // What is negative goes down from 0, apart from what goes up.
    let above = 0
    let below = 0
    figures.forEach((figure, index) => {
      const own = figure ?? 0
      const size = stack === 'value' ? own : total === 0 ? 0 : (100 * own) / total
      const base = size < 0 ? below : above
      if (size < 0) below += size
      else above += size
      const layer = layers[index] as Layer
      layer.base.push(base)
      // Shares added up may pass 100 by a hair, which would put the last one out of its axis.
      const top = stack === 'share' ? Math.min(100, base + size) : base + size
      layer.top.push(empty ? null : top)
    })
  })
  return layers
}
