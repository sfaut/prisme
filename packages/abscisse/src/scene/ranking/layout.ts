/**
 * Layout of a ranking: a podium without periods, else the ranks period after period. The names
 * stand beside their marks: there is no legend.
 */

import { limitOf } from '../../settings/words'
import type { ChartMessage } from '../../messages'
import { prepareHeadings } from '../headings'
import { textOfX } from '../kinds'
import { entriesOf } from '../legend'
import { drawNotes } from '../notes'
import type { Setting } from '../setting'
import type { Scene } from '../shapes'
import { drawBump } from './bump'
import { drawPodium } from './podium'
import { isShown, type RankingModel } from './standings'

/**
 * Series named in the sentence that tells the drawing.
 */
const TOLD = 5

/**
 * Places a ranking.
 *
 * @param model Figures.
 * @param setting Settings, size and texts.
 */
export function layoutRanking(model: RankingModel, setting: Setting): Scene {
  const { size, describe } = setting
  const headings = prepareHeadings(setting)
  const notes = drawNotes(
    notesOf(model, setting).map((message) => ({ text: describe(message), warning: true })),
    setting,
  )
  const top = headings.height
  const room = {
    left: 0,
    right: size.width,
    top,
    bottom: Math.max(top + 1, size.height - notes.height),
  }
  const drawn = model.alone ? drawPodium(model, room, setting) : drawBump(model, room, setting)
  return {
    ...size,
    label: summaryOf(model, setting),
    spots: [],
    series: entriesOf(model.figures, setting),
    plot: null,
    ...drawn,
    shapes: [...headings.shapes, ...drawn.shapes, ...notes.shapes],
  }
}

/**
 * What a ranking must tell: what it leaves out, and too many lines to follow.
 *
 * @param model Figures.
 * @param setting Settings.
 */
function notesOf({ figures, alone, ranks }: RankingModel, { options }: Setting): ChartMessage[] {
  const crowded = limitOf(options.crowdedAbove)
  const without = alone ? ranks.filter(([rank]) => rank === null).length : 0
  const most = limitOf(options.ranking.maxRanks)
  const lines = ranks.filter((own) => own.some((rank) => isShown(rank, most))).length
  return [
    ...figures.notes.map(({ code, count }) => ({ code, values: { count } })),
    ...(without > 0 ? [{ code: 'value-missing', values: { count: without } }] : []),
    ...(!alone && lines > crowded ? [{ code: 'crowded', values: { count: lines } }] : []),
  ]
}

/**
 * Says what a ranking shows, in a sentence: its first ones, at the last period.
 *
 * @param model Figures.
 * @param setting Settings and texts.
 */
function summaryOf({ figures, alone, ranks, rows }: RankingModel, setting: Setting): string {
  const { spec, options, format, describe } = setting
  const last = figures.x.length - 1
  const ranked = [...figures.series.keys()]
    .filter((index) => ranks[index]?.[last] !== null)
    .toSorted((a, b) => (rows[a]?.[last] ?? 0) - (rows[b]?.[last] ?? 0))
  const names = ranked.slice(0, TOLD).map((index) => {
    const { name = '', field = '', values = [] } = figures.series[index] ?? {}
    return `${ranks[index]?.[last]}. ${name} ${format(values[last] ?? 0, field, 'label')}`
  })
  const more = ranked.length > TOLD ? [`+${ranked.length - TOLD}`] : []
  const write = (place: number) =>
    textOfX(figures, place, (value) => format(value, spec.x?.field ?? '', 'label'))
  const measure = spec.y[0]?.label ?? spec.y[0]?.field ?? ''
  const values = { measure, names: [...names, ...more].join(', ') }
  const headings = [options.title.text, options.subtitle.text].filter((text) => text !== '')
  const summary = alone
    ? { code: 'ranking-podium-summary', values }
    : { code: 'ranking-summary', values: { ...values, first: write(0), last: write(last) } }
  return [...headings, describe(summary)].join('. ')
}
