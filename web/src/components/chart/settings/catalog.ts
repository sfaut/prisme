/**
 * Settings of the charts, in one table: their name, their text, their control, their default. The
 * preferences and the panel beside a chart draw their form from it, and `options.ts` makes the
 * options of Abscisse from it: a setting is added here alone.
 *
 * The name of a setting is what is saved, and its path in the options of Abscisse; a setting that
 * is not one of them (`option: null`) is read where it serves, `numbers.ts` for those of the
 * numbers. The defaults are those of Abscisse, which a test checks.
 */

import { Database, Hash, MessageSquare, Move3d, Palette, Shapes, Target, Type } from '@lucide/vue'
import type { Component } from 'vue'

import { i18n } from '@/i18n'

import { GAUGE } from './gauge'
import { HEATMAP } from './heatmap'
import { type ChartKind, KINDS } from './kinds'
import {
  type Choice,
  orAuto,
  percent,
  pixels,
  type Setting,
  type SettingGroup,
  share,
  zeroAs,
} from './setting'
import { UNIT } from './unit'

export type { Setting } from './setting'

const t = i18n.global.t

/**
 * Category of settings: a title of the preferences, an icon of the panel of a chart.
 */
export interface SettingCategory {
  id: string
  icon: Component
  label: () => string
  groups: readonly SettingGroup[]
}

/**
 * Kinds drawn on two axes, those with several series, and the round ones.
 */
const ON_AXES: readonly ChartKind[] = ['line', 'bar', 'histogram']
const WITH_SERIES: readonly ChartKind[] = ['line', 'bar']
const ROUND: readonly ChartKind[] = ['pie', 'donut']

/**
 * Kinds whose legend tells the rings, the parts, or the colors of the cells.
 */
const NAMED: readonly ChartKind[] = ['gauge', 'radial', 'unit', 'waffle', 'heatmap', 'calendar']

/**
 * Size of a chart that does not follow its container, in pixels.
 */
const FIXED_SIZE = { width: 640, height: 300 }

/**
 * Values of Abscisse for the area under the lines.
 */
const AREAS: Record<string, boolean | 'auto'> = { auto: 'auto', always: true, never: false }

/**
 * Sides of a title.
 */
const SIDES: readonly Choice[] = [
  ['left', () => t('chart.choice.left')],
  ['center', () => t('chart.choice.center')],
  ['right', () => t('chart.choice.right')],
]

/**
 * Scales of an axis.
 */
const SCALES: readonly Choice[] = [
  ['linear', () => t('chart.choice.linear')],
  ['log', () => t('chart.choice.log')],
]

/**
 * Points marked on a line or on an outline.
 */
const POINTS: readonly Choice[] = [
  ['none', () => t('chart.choice.none')],
  ['all', () => t('chart.choice.all_points')],
]

/**
 * What a line or an outline does where a value is missing.
 */
const MISSING: readonly Choice[] = [
  ['cut', () => t('chart.choice.cut_line')],
  ['zero', () => t('chart.choice.at_zero')],
  ['join', () => t('chart.choice.joined')],
  ['dashed', () => t('chart.choice.dashed')],
]

/**
 * Order of what a chart draws, beside its columns, which the panel offers by itself.
 */
const DATA: SettingGroup = {
  id: 'data',
  settings: [
    {
      name: 'sort',
      label: () => t('chart.setting.sort'),
      kinds: ['bar', 'funnel', ...ROUND, 'radial', 'unit', 'waffle'],
      own: true,
      option: null,
      control: {
        type: 'choice',
        fallback: 'auto',
        choices: [
          ['auto', () => t('chart.choice.auto')],
          ['data', () => t('chart.choice.as_rows')],
          ['value', () => t('chart.choice.greatest_first')],
        ],
      },
    },
    {
      name: 'best',
      label: () => t('chart.setting.best'),
      kinds: ['ranking'],
      own: true,
      option: null,
      control: {
        type: 'choice',
        fallback: 'highest',
        choices: [
          ['highest', () => t('chart.choice.highest')],
          ['lowest', () => t('chart.choice.lowest')],
        ],
      },
    },
  ],
}

/**
 * How the series and the bars stand together.
 */
const ARRANGEMENT: SettingGroup = {
  id: 'arrangement',
  settings: [
    {
      name: 'stack',
      label: () => t('chart.setting.stack'),
      kinds: WITH_SERIES,
      own: true,
      option: null,
      control: {
        type: 'choice',
        fallback: 'none',
        choices: [
          ['none', () => t('chart.choice.none')],
          ['value', () => t('chart.choice.in_values')],
          ['share', () => t('chart.choice.in_shares')],
        ],
      },
    },
    {
      name: 'direction',
      label: () => t('chart.setting.direction'),
      kinds: ['bar', 'funnel'],
      own: true,
      option: null,
      control: {
        type: 'choice',
        fallback: 'vertical',
        choices: [
          ['vertical', () => t('chart.choice.vertical')],
          ['horizontal', () => t('chart.choice.horizontal')],
        ],
      },
    },
  ],
}

/**
 * Settings of the lines.
 */
const LINE: SettingGroup = {
  id: 'line',
  label: () => t('chart.group.line'),
  settings: [
    {
      name: 'line.curve',
      label: () => t('chart.setting.line_curve'),
      help: () => t('chart.help.line_curve'),
      kinds: ['line'],
      control: {
        type: 'choice',
        fallback: 'straight',
        choices: [
          ['straight', () => t('chart.choice.straight')],
          ['smooth', () => t('chart.choice.smooth')],
          ['step', () => t('chart.choice.step')],
        ],
      },
    },
    {
      name: 'line.width',
      label: () => t('chart.setting.line_width'),
      kinds: ['line'],
      control: { type: 'number', fallback: 2, min: 1, max: 6, unit: pixels },
    },
    {
      name: 'line.points',
      label: () => t('chart.setting.line_points'),
      help: () => t('chart.help.line_points'),
      kinds: ['line'],
      control: {
        type: 'choice',
        fallback: 'none',
        choices: POINTS,
      },
    },
    {
      name: 'line.area',
      label: () => t('chart.setting.line_area'),
      help: () => t('chart.help.line_area'),
      kinds: ['line'],
      option: (value) => AREAS[String(value)],
      control: {
        type: 'choice',
        fallback: 'auto',
        choices: [
          ['auto', () => t('chart.choice.stacked')],
          ['always', () => t('chart.choice.always')],
          ['never', () => t('chart.choice.never')],
        ],
      },
    },
    {
      name: 'line.areaOpacity',
      label: () => t('chart.setting.area_opacity'),
      help: () => t('chart.help.area_opacity'),
      kinds: ['line'],
      option: share,
      control: { type: 'number', fallback: 25, min: 0, max: 100, unit: percent },
    },
    {
      name: 'line.missing',
      label: () => t('chart.setting.missing'),
      help: () => t('chart.help.missing'),
      kinds: ['line'],
      control: {
        type: 'choice',
        fallback: 'cut',
        choices: MISSING,
      },
    },
    {
      name: 'edges',
      label: () => t('chart.setting.edges'),
      help: () => t('chart.help.edges'),
      kinds: ['line'],
      option: (value) => (value === true ? 'extent' : 'full'),
      control: { type: 'switch', fallback: true },
    },
  ],
}

/**
 * Settings of the bars.
 */
const BAR: SettingGroup = {
  id: 'bar',
  label: () => t('chart.group.bar'),
  settings: [
    {
      name: 'bar.cornerRadius',
      label: () => t('chart.setting.corner_radius'),
      help: () => t('chart.help.corner_radius'),
      kinds: ['bar', 'histogram'],
      control: { type: 'number', fallback: 1, min: 0, max: 8, unit: pixels },
    },
    {
      name: 'bar.maxWidth',
      label: () => t('chart.setting.bar_width'),
      help: () => t('chart.help.bar_width'),
      kinds: ['bar'],
      control: { type: 'number', fallback: 40, min: 8, max: 80, unit: pixels },
    },
  ],
}

/**
 * Settings of the pies and of the donuts.
 */
const PIE: SettingGroup = {
  id: 'pie',
  label: () => t('chart.group.pie'),
  settings: [
    {
      name: 'pie.hole',
      label: () => t('chart.setting.pie_hole'),
      help: () => t('chart.help.pie_hole'),
      kinds: ['donut'],
      option: share,
      control: { type: 'number', fallback: 60, min: 10, max: 90, unit: percent },
    },
    {
      name: 'pie.center',
      label: () => t('chart.setting.pie_center'),
      help: () => t('chart.help.pie_center'),
      kinds: ['donut'],
      control: {
        type: 'choice',
        fallback: 'total',
        choices: [
          ['total', () => t('chart.choice.total')],
          ['title', () => t('chart.choice.title')],
          ['both', () => t('chart.choice.title_total')],
          ['none', () => t('chart.choice.none')],
        ],
      },
    },
    {
      name: 'pie.labels',
      label: () => t('chart.setting.pie_labels'),
      help: () => t('chart.help.pie_labels'),
      kinds: ROUND,
      control: {
        type: 'choice',
        fallback: 'outside',
        choices: [
          ['outside', () => t('chart.choice.outside')],
          ['inside', () => t('chart.choice.inside')],
          ['none', () => t('chart.choice.none_f')],
        ],
      },
    },
    {
      name: 'pie.labelContent',
      label: () => t('chart.setting.pie_label_content'),
      help: () => t('chart.help.pie_label_content'),
      kinds: ROUND,
      control: {
        type: 'several',
        fallback: ['name', 'share'],
        choices: [
          ['name', () => t('chart.choice.name')],
          ['value', () => t('chart.choice.value')],
          ['share', () => t('chart.choice.share')],
        ],
      },
    },
    {
      name: 'pie.others.minShare',
      label: () => t('chart.setting.pie_min_share'),
      help: () => t('chart.help.pie_min_share'),
      kinds: ROUND,
      option: share,
      control: { type: 'number', fallback: 2, min: 0, max: 20, unit: percent },
    },
    {
      name: 'pie.others.maxSlices',
      label: () => t('chart.setting.pie_max_slices'),
      help: () => t('chart.help.pie_max_slices'),
      kinds: ROUND,
      option: zeroAs('all'),
      control: {
        type: 'number',
        fallback: 8,
        min: 0,
        max: 24,
        unit: () => t('chart.unit.slices'),
      },
    },
  ],
}

/**
 * Settings of the histograms.
 */
const HISTOGRAM: SettingGroup = {
  id: 'histogram',
  label: () => t('chart.group.histogram'),
  settings: [
    {
      name: 'bins.width',
      label: () => t('chart.setting.bins_width'),
      kinds: ['histogram'],
      own: true,
      option: null,
      control: { type: 'bound', fallback: '', min: 0 },
    },
    {
      name: 'bins.min',
      label: () => t('chart.setting.bins_min'),
      kinds: ['histogram'],
      own: true,
      option: null,
      control: { type: 'bound', fallback: '' },
    },
    {
      name: 'bins.max',
      label: () => t('chart.setting.bins_max'),
      kinds: ['histogram'],
      own: true,
      option: null,
      control: { type: 'bound', fallback: '' },
    },
    {
      name: 'histogram.count',
      label: () => t('chart.setting.histogram_count'),
      help: () => t('chart.help.histogram_count'),
      kinds: ['histogram'],
      when: ({ value }) => value('bins.width') === '',
      control: { type: 'number', fallback: 20, min: 2, max: 100 },
    },
    {
      name: 'histogram.empty',
      label: () => t('chart.setting.histogram_empty'),
      help: () => t('chart.help.histogram_empty'),
      kinds: ['histogram'],
      control: {
        type: 'choice',
        fallback: 'zero',
        choices: [
          ['zero', () => t('chart.choice.at_zero')],
          ['omit', () => t('chart.choice.omitted')],
        ],
      },
    },
  ],
}

/**
 * Settings of the Sankey.
 */
const SANKEY: SettingGroup = {
  id: 'sankey',
  label: () => t('chart.group.sankey'),
  settings: [
    {
      name: 'sankey.gap',
      label: () => t('chart.setting.sankey_gap'),
      help: () => t('chart.help.sankey_gap'),
      kinds: ['sankey'],
      control: { type: 'number', fallback: 0, min: 0, max: 12, unit: pixels },
    },
    {
      name: 'sankey.bend',
      label: () => t('chart.setting.sankey_bend'),
      help: () => t('chart.help.sankey_bend'),
      kinds: ['sankey'],
      option: share,
      control: { type: 'number', fallback: 70, min: 0, max: 100, unit: percent },
    },
    {
      name: 'sankey.border',
      label: () => t('chart.setting.sankey_border'),
      help: () => t('chart.help.sankey_border'),
      kinds: ['sankey'],
      control: { type: 'number', fallback: 1, min: 0, max: 4, unit: pixels },
    },
    {
      name: 'sankey.nodeGap',
      label: () => t('chart.setting.sankey_node_gap'),
      kinds: ['sankey'],
      control: { type: 'number', fallback: 18, min: 4, max: 40, unit: pixels },
    },
    {
      name: 'sankey.nodeWidth',
      label: () => t('chart.setting.sankey_node_width'),
      kinds: ['sankey'],
      control: { type: 'number', fallback: 12, min: 4, max: 40, unit: pixels },
    },
    {
      name: 'sankey.opacity',
      label: () => t('chart.setting.sankey_opacity'),
      kinds: ['sankey'],
      option: share,
      control: { type: 'number', fallback: 45, min: 10, max: 100, unit: percent },
    },
  ],
}

/**
 * Settings of the rankings.
 */
const RANKING: SettingGroup = {
  id: 'ranking',
  label: () => t('chart.group.ranking'),
  settings: [
    {
      name: 'ranking.maxRanks',
      label: () => t('chart.setting.ranking_max_ranks'),
      help: () => t('chart.help.ranking_max_ranks'),
      kinds: ['ranking'],
      option: zeroAs('all'),
      control: { type: 'number', fallback: 0, min: 0, max: 50 },
    },
    {
      name: 'ranking.width',
      label: () => t('chart.setting.line_width'),
      kinds: ['ranking'],
      control: { type: 'number', fallback: 3, min: 1, max: 12, unit: pixels },
    },
    {
      name: 'ranking.bend',
      label: () => t('chart.setting.ranking_bend'),
      help: () => t('chart.help.ranking_bend'),
      kinds: ['ranking'],
      option: share,
      control: { type: 'number', fallback: 50, min: 0, max: 100, unit: percent },
    },
    {
      name: 'ranking.names',
      label: () => t('chart.setting.ranking_names'),
      help: () => t('chart.help.ranking_names'),
      kinds: ['ranking'],
      control: {
        type: 'choice',
        fallback: 'both',
        choices: [
          ['both', () => t('chart.choice.both_sides')],
          ['end', () => t('chart.choice.at_end')],
        ],
      },
    },
    {
      name: 'ranking.faded',
      label: () => t('chart.setting.ranking_faded'),
      help: () => t('chart.help.ranking_faded'),
      kinds: ['ranking'],
      control: { type: 'switch', fallback: true },
    },
    {
      name: 'ranking.difference',
      label: () => t('chart.setting.ranking_difference'),
      help: () => t('chart.help.ranking_difference'),
      kinds: ['ranking'],
      control: { type: 'switch', fallback: false },
    },
  ],
}

/**
 * Settings of the radar.
 */
const RADAR: SettingGroup = {
  id: 'radar',
  label: () => t('chart.group.radar'),
  settings: [
    {
      name: 'radar.width',
      label: () => t('chart.setting.line_width'),
      kinds: ['radar'],
      control: { type: 'number', fallback: 2, min: 1, max: 6, unit: pixels },
    },
    {
      name: 'radar.points',
      label: () => t('chart.setting.line_points'),
      help: () => t('chart.help.line_points'),
      kinds: ['radar'],
      control: { type: 'choice', fallback: 'none', choices: POINTS },
    },
    {
      name: 'radar.areaOpacity',
      label: () => t('chart.setting.area_opacity'),
      help: () => t('chart.help.area_opacity'),
      kinds: ['radar'],
      option: share,
      control: { type: 'number', fallback: 25, min: 0, max: 100, unit: percent },
    },
    {
      name: 'radar.missing',
      label: () => t('chart.setting.missing'),
      help: () => t('chart.help.missing'),
      kinds: ['radar'],
      control: { type: 'choice', fallback: 'cut', choices: MISSING },
    },
  ],
}

/**
 * Settings of the funnel.
 */
const FUNNEL: SettingGroup = {
  id: 'funnel',
  label: () => t('chart.group.funnel'),
  settings: [
    {
      name: 'funnel.cornerRadius',
      label: () => t('chart.setting.corner_radius'),
      help: () => t('chart.help.corner_radius'),
      kinds: ['funnel'],
      control: { type: 'number', fallback: 1, min: 0, max: 8, unit: pixels },
    },
    {
      name: 'funnel.shares',
      label: () => t('chart.setting.funnel_shares'),
      help: () => t('chart.help.funnel_shares'),
      kinds: ['funnel'],
      control: {
        type: 'choice',
        fallback: 'both',
        choices: [
          ['both', () => t('chart.choice.both_shares')],
          ['first', () => t('chart.choice.of_first')],
          ['previous', () => t('chart.choice.of_previous')],
          ['none', () => t('chart.choice.none_f')],
        ],
      },
    },
    {
      name: 'funnel.joined',
      label: () => t('chart.setting.funnel_joined'),
      kinds: ['funnel'],
      control: { type: 'switch', fallback: true },
    },
  ],
}

/**
 * Settings of the numbers, read by `numbers.ts`.
 */
const NUMBERS: SettingGroup = {
  id: 'numbers',
  settings: [
    {
      name: 'format',
      label: () => t('chart.setting.format'),
      own: true,
      option: null,
      control: {
        type: 'choice',
        fallback: 'number',
        choices: [
          ['number', () => t('chart.choice.number')],
          ['money', () => t('chart.choice.money')],
        ],
      },
    },
    {
      name: 'currency',
      label: () => t('chart.setting.currency'),
      help: () => t('chart.help.currency'),
      when: ({ value }) => value('format') === 'money',
      option: null,
      control: { type: 'currency', fallback: 'EUR' },
    },
    {
      name: 'compact',
      label: () => t('chart.setting.compact'),
      help: () => t('chart.help.compact'),
      option: null,
      control: {
        type: 'choice',
        fallback: 'never',
        choices: [
          ['never', () => t('chart.choice.never')],
          ['axes', () => t('chart.choice.on_axes')],
          ['labels', () => t('chart.choice.on_labels')],
          ['everywhere', () => t('chart.choice.everywhere')],
        ],
      },
    },
    {
      name: 'compact.digits',
      label: () => t('chart.setting.compact_digits'),
      help: () => t('chart.help.compact_digits'),
      when: ({ value }) => value('compact') !== 'never',
      option: null,
      control: { type: 'number', fallback: 1, min: 0, max: 3 },
    },
    {
      name: 'digits',
      label: () => t('chart.setting.digits'),
      help: () => t('chart.help.digits'),
      option: null,
      control: {
        type: 'choice',
        fallback: 'auto',
        choices: [
          ['auto', () => t('chart.choice.as_data')],
          ...['0', '1', '2', '3', '4'].map((digits): Choice => [digits, () => digits]),
        ],
      },
    },
    {
      name: 'share.digits',
      label: () => t('chart.setting.share_digits'),
      help: () => t('chart.help.share_digits'),
      option: null,
      control: { type: 'number', fallback: 1, min: 0, max: 3 },
    },
  ],
}

/**
 * Settings of the axes.
 */
const AXES: SettingGroup = {
  id: 'axes',
  settings: [
    {
      name: 'axes.x.title',
      label: () => t('chart.setting.x_title'),
      kinds: ON_AXES,
      own: true,
      control: { type: 'text', fallback: '' },
    },
    {
      name: 'axes.y.title',
      label: () => t('chart.setting.y_title'),
      kinds: ON_AXES,
      own: true,
      control: { type: 'text', fallback: '' },
    },
    {
      name: 'axes.y.min',
      label: () => t('chart.setting.y_min'),
      kinds: [...ON_AXES, 'radar'],
      own: true,
      option: orAuto,
      control: { type: 'bound', fallback: '' },
    },
    {
      name: 'axes.y.max',
      label: () => t('chart.setting.y_max'),
      kinds: [...ON_AXES, 'radar'],
      own: true,
      option: orAuto,
      control: { type: 'bound', fallback: '' },
    },
    {
      name: 'axes.y.scale',
      label: () => t('chart.setting.y_scale'),
      kinds: [...ON_AXES, 'radar'],
      own: true,
      control: { type: 'choice', fallback: 'linear', choices: SCALES },
    },
    {
      name: 'axes.x.min',
      label: () => t('chart.setting.x_min'),
      kinds: WITH_SERIES,
      own: true,
      when: ({ numericX }) => numericX,
      option: orAuto,
      control: { type: 'bound', fallback: '' },
    },
    {
      name: 'axes.x.max',
      label: () => t('chart.setting.x_max'),
      kinds: WITH_SERIES,
      own: true,
      when: ({ numericX }) => numericX,
      option: orAuto,
      control: { type: 'bound', fallback: '' },
    },
    {
      name: 'axes.x.scale',
      label: () => t('chart.setting.x_scale'),
      kinds: ['line'],
      own: true,
      when: ({ numericX }) => numericX,
      control: { type: 'choice', fallback: 'linear', choices: SCALES },
    },
    {
      name: 'axes.y.grid',
      label: () => t('chart.setting.grid'),
      help: () => t('chart.help.grid'),
      kinds: [...ON_AXES, 'radar'],
      control: { type: 'switch', fallback: true },
    },
    {
      name: 'axes.x.labels.overflow',
      label: () => t('chart.setting.overflow'),
      help: () => t('chart.help.overflow'),
      kinds: ON_AXES,
      control: {
        type: 'choice',
        fallback: 'auto',
        choices: [
          ['auto', () => t('chart.choice.auto')],
          ['thin', () => t('chart.choice.one_in_two')],
          ['rotate', () => t('chart.choice.turned')],
          ['wrap', () => t('chart.choice.wrapped')],
          ['truncate', () => t('chart.choice.cut')],
        ],
      },
    },
    {
      name: 'axes.x.labels.maxLength',
      label: () => t('chart.setting.max_length'),
      help: () => t('chart.help.max_length'),
      kinds: ON_AXES,
      control: { type: 'number', fallback: 90, min: 30, max: 300, unit: pixels },
    },
    {
      name: 'axes.y.fromZero',
      label: () => t('chart.setting.from_zero'),
      help: () => t('chart.help.from_zero'),
      kinds: ['line'],
      control: { type: 'switch', fallback: false },
    },
  ],
}

/**
 * Settings of the guides that follow the pointer.
 */
const GUIDES: SettingGroup = {
  id: 'guides',
  settings: [
    {
      name: 'guides.x.line',
      label: () => t('chart.setting.guide_x'),
      help: () => t('chart.help.guide_x'),
      kinds: ON_AXES,
      control: {
        type: 'choice',
        fallback: 'auto',
        choices: [
          ['auto', () => t('chart.choice.auto')],
          ['solid', () => t('chart.choice.solid')],
          ['dashed', () => t('chart.choice.dashed')],
          ['band', () => t('chart.choice.band')],
          ['none', () => t('chart.choice.none')],
        ],
      },
    },
    {
      name: 'guides.y.line',
      label: () => t('chart.setting.guide_y'),
      help: () => t('chart.help.guide_y'),
      kinds: ON_AXES,
      control: {
        type: 'choice',
        fallback: 'none',
        choices: [
          ['none', () => t('chart.choice.none')],
          ['solid', () => t('chart.choice.solid')],
          ['dashed', () => t('chart.choice.dashed')],
        ],
      },
    },
    {
      name: 'guides.x.label',
      label: () => t('chart.setting.guide_x_label'),
      help: () => t('chart.help.guide_x_label'),
      kinds: ON_AXES,
      control: { type: 'switch', fallback: false },
    },
    {
      name: 'guides.y.label',
      label: () => t('chart.setting.guide_y_label'),
      help: () => t('chart.help.guide_y_label'),
      kinds: ON_AXES,
      control: { type: 'switch', fallback: false },
    },
  ],
}

/**
 * Settings of the texts around the marks.
 */
const TEXTS: SettingGroup = {
  id: 'texts',
  settings: [
    {
      name: 'title.text',
      label: () => t('chart.setting.title'),
      own: true,
      control: { type: 'text', fallback: '' },
    },
    {
      name: 'subtitle.text',
      label: () => t('chart.setting.subtitle'),
      own: true,
      control: { type: 'text', fallback: '' },
    },
    {
      name: 'legend.place',
      label: () => t('chart.setting.legend'),
      help: () => t('chart.help.legend'),
      kinds: [...WITH_SERIES, 'radar', ...ROUND, ...NAMED],
      control: {
        type: 'choice',
        fallback: 'top',
        choices: [
          ['top', () => t('chart.choice.top')],
          ['right', () => t('chart.choice.right')],
          ['bottom', () => t('chart.choice.bottom')],
          ['none', () => t('chart.choice.none_f')],
        ],
      },
    },
    {
      name: 'legend.singleSeries',
      label: () => t('chart.setting.legend_single_series'),
      help: () => t('chart.help.legend_single_series'),
      kinds: [...WITH_SERIES, 'radar'],
      control: { type: 'switch', fallback: false },
    },
    {
      name: 'valueLabels.show',
      label: () => t('chart.setting.value_labels'),
      help: () => t('chart.help.value_labels'),
      kinds: ON_AXES,
      control: {
        type: 'choice',
        fallback: 'none',
        choices: [
          ['none', () => t('chart.choice.none_f')],
          ['all', () => t('chart.choice.all_values')],
          ['last', () => t('chart.choice.last_value')],
          ['extremes', () => t('chart.choice.extremes')],
        ],
      },
    },
    {
      name: 'valueLabels.overlap',
      label: () => t('chart.setting.value_overlap'),
      help: () => t('chart.help.value_overlap'),
      kinds: ON_AXES,
      control: {
        type: 'choice',
        fallback: 'hide',
        choices: [
          ['hide', () => t('chart.choice.hidden')],
          ['keep', () => t('chart.choice.kept')],
        ],
      },
    },
    {
      name: 'title.align',
      label: () => t('chart.setting.title_align'),
      control: { type: 'choice', fallback: 'left', choices: SIDES },
    },
    {
      name: 'title.fontSize',
      label: () => t('chart.setting.title_font_size'),
      control: { type: 'number', fallback: 16, min: 8, max: 48, unit: pixels },
    },
    {
      name: 'title.bold',
      label: () => t('chart.setting.title_bold'),
      control: { type: 'switch', fallback: true },
    },
    {
      name: 'title.color',
      label: () => t('chart.setting.title_color'),
      option: orAuto,
      control: { type: 'color', fallback: '' },
    },
    {
      name: 'subtitle.align',
      label: () => t('chart.setting.subtitle_align'),
      control: { type: 'choice', fallback: 'left', choices: SIDES },
    },
    {
      name: 'subtitle.fontSize',
      label: () => t('chart.setting.subtitle_font_size'),
      control: { type: 'number', fallback: 13, min: 8, max: 48, unit: pixels },
    },
    {
      name: 'subtitle.bold',
      label: () => t('chart.setting.subtitle_bold'),
      control: { type: 'switch', fallback: false },
    },
    {
      name: 'subtitle.color',
      label: () => t('chart.setting.subtitle_color'),
      option: orAuto,
      control: { type: 'color', fallback: '' },
    },
  ],
}

/**
 * Settings of the tooltip.
 */
const TOOLTIP: SettingGroup = {
  id: 'tooltip',
  settings: [
    {
      name: 'tooltip.trigger',
      label: () => t('chart.setting.tooltip_trigger'),
      help: () => t('chart.help.tooltip_trigger'),
      control: {
        type: 'choice',
        fallback: 'x',
        choices: [
          ['x', () => t('chart.choice.everywhere')],
          ['mark', () => t('chart.choice.mark')],
          ['none', () => t('chart.choice.never')],
        ],
      },
    },
    {
      name: 'tooltip.place',
      label: () => t('chart.setting.tooltip_place'),
      help: () => t('chart.help.tooltip_place'),
      when: ({ value }) => value('tooltip.trigger') !== 'none',
      control: {
        type: 'choice',
        fallback: 'pointer',
        choices: [
          ['pointer', () => t('chart.choice.near_pointer')],
          ['beside', () => t('chart.choice.beside_mark')],
          ['over', () => t('chart.choice.over_mark')],
        ],
      },
    },
    {
      name: 'tooltip.values',
      label: () => t('chart.setting.tooltip_values'),
      kinds: [...WITH_SERIES, 'radar', 'ranking'],
      control: {
        type: 'choice',
        fallback: 'all',
        choices: [
          ['all', () => t('chart.choice.every_series')],
          ['pointed', () => t('chart.choice.pointed')],
        ],
      },
    },
    {
      name: 'tooltip.sort',
      label: () => t('chart.setting.tooltip_sort'),
      kinds: [...WITH_SERIES, 'radar'],
      control: {
        type: 'choice',
        fallback: 'series',
        choices: [
          ['series', () => t('chart.choice.series_order')],
          ['value', () => t('chart.choice.by_value')],
        ],
      },
    },
    {
      name: 'tooltip.swatch',
      label: () => t('chart.setting.tooltip_swatch'),
      control: { type: 'switch', fallback: true },
    },
    {
      name: 'tooltip.total',
      label: () => t('chart.setting.tooltip_total'),
      kinds: WITH_SERIES,
      control: { type: 'switch', fallback: false },
    },
    {
      name: 'tooltip.shares',
      label: () => t('chart.setting.tooltip_shares'),
      kinds: WITH_SERIES,
      control: { type: 'switch', fallback: false },
    },
    {
      name: 'tooltip.background',
      label: () => t('chart.setting.tooltip_background'),
      control: {
        type: 'choice',
        fallback: 'dark',
        choices: [
          ['dark', () => t('chart.choice.dark')],
          ['page', () => t('chart.choice.as_page')],
        ],
      },
    },
    {
      name: 'tooltip.opacity',
      label: () => t('chart.setting.tooltip_opacity'),
      option: share,
      control: { type: 'number', fallback: 85, min: 30, max: 100, unit: percent },
    },
  ],
}

/**
 * Look of the whole chart: the palette, and what a new chart starts with.
 */
const LOOK: SettingGroup = {
  id: 'look',
  settings: [
    {
      name: 'palette',
      label: () => t('chart.setting.palette'),
      help: () => t('chart.palette.help'),
      option: null,
      control: { type: 'palette', fallback: 'vive' },
    },
    {
      name: 'kind',
      label: () => t('chart.setting.kind'),
      help: () => t('chart.help.kind'),
      preferences: true,
      option: null,
      control: {
        type: 'choice',
        fallback: 'bar',
        choices: KINDS.map(({ value, label }): Choice => [value, label]),
      },
    },
    {
      name: 'height',
      label: () => t('chart.setting.height'),
      help: () => t('chart.help.height'),
      preferences: true,
      option: null,
      control: { type: 'number', fallback: 320, min: 160, max: 800, unit: pixels },
    },
    {
      name: 'crowdedAbove',
      label: () => t('chart.setting.crowded_above'),
      help: () => t('chart.help.crowded_above'),
      preferences: true,
      kinds: ON_AXES,
      option: zeroAs('none'),
      control: {
        type: 'number',
        fallback: 50,
        min: 0,
        max: 1000,
        unit: () => t('chart.unit.categories'),
      },
    },
    {
      name: 'size',
      label: () => t('chart.setting.size'),
      help: () => t('chart.help.size'),
      own: true,
      option: (value) => (value === true ? FIXED_SIZE : 'container'),
      control: { type: 'switch', fallback: false },
    },
    {
      name: 'interactive',
      label: () => t('chart.setting.interactive'),
      help: () => t('chart.help.interactive'),
      own: true,
      control: { type: 'switch', fallback: true },
    },
  ],
}

/**
 * Every setting, by category.
 */
export const CATEGORIES: readonly SettingCategory[] = [
  { id: 'data', icon: Database, label: () => t('chart.category.data'), groups: [DATA] },
  { id: 'look', icon: Palette, label: () => t('chart.category.look'), groups: [LOOK] },
  {
    id: 'shape',
    icon: Shapes,
    label: () => t('chart.category.shape'),
    groups: [
      ARRANGEMENT,
      LINE,
      BAR,
      PIE,
      HISTOGRAM,
      SANKEY,
      RANKING,
      RADAR,
      FUNNEL,
      GAUGE,
      UNIT,
      HEATMAP,
    ],
  },
  { id: 'numbers', icon: Hash, label: () => t('chart.category.numbers'), groups: [NUMBERS] },
  { id: 'axes', icon: Move3d, label: () => t('chart.category.axes'), groups: [AXES] },
  { id: 'marks', icon: Target, label: () => t('chart.category.marks'), groups: [GUIDES] },
  { id: 'texts', icon: Type, label: () => t('chart.category.texts'), groups: [TEXTS] },
  {
    id: 'tooltip',
    icon: MessageSquare,
    label: () => t('chart.category.tooltip'),
    groups: [TOOLTIP],
  },
]

/**
 * Every setting, by its name.
 */
export const SETTINGS: ReadonlyMap<string, Setting> = new Map(
  CATEGORIES.flatMap(({ groups }) => groups.flatMap(({ settings }) => settings)).map((setting) => [
    setting.name,
    setting,
  ]),
)
