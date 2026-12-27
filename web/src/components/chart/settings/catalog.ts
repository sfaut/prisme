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

import type { ChartValue } from '@/api/generated/ChartValue'
import { i18n } from '@/i18n'

import { type ChartKind, KINDS } from './kinds'

const t = i18n.global.t

/**
 * A choice: its value and its text.
 */
export type Choice = readonly [value: string, label: () => string]

/**
 * What a setting is changed with, and its default.
 */
export type SettingControl =
  | { type: 'switch'; fallback: boolean }
  | { type: 'choice'; fallback: string; choices: readonly Choice[] }
  | { type: 'several'; fallback: string[]; choices: readonly Choice[] }
  | { type: 'number'; fallback: number; min: number; max: number; unit?: () => string }
  | { type: 'bound'; fallback: ''; min?: number }
  | { type: 'text'; fallback: '' }
  | { type: 'color'; fallback: '' }
  | { type: 'currency'; fallback: string }
  | { type: 'palette'; fallback: string }

/**
 * What tells whether a setting of a chart is of use.
 */
export interface SettingContext {
  /**
   * Value of another setting, by its name.
   */
  value: (name: string) => ChartValue
  /**
   * Are the values of X numbers?
   */
  numericX: boolean
}

/**
 * A setting.
 */
export interface Setting {
  /**
   * What is saved, and the path in the options of Abscisse.
   */
  name: string
  label: () => string
  help?: () => string
  control: SettingControl

  /**
   * Kinds it changes; absent, all of them.
   */
  kinds?: readonly ChartKind[]

  /**
   * In the preferences only, a chart having no use for it.
   */
  preferences?: true

  /**
   * In each chart only, as it says something of its data.
   */
  own?: true

  /**
   * Is it of use with these values? Absent, always.
   */
  when?: (context: SettingContext) => boolean

  /**
   * Makes the value of Abscisse from that of the setting; absent, the same; `null`, not an option
   * of Abscisse.
   */
  option?: ((value: ChartValue) => unknown) | null
}

/**
 * Settings of one kind of chart, under its name.
 */
export interface SettingGroup {
  id: string
  label?: () => string
  settings: readonly Setting[]
}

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
const ON_AXES: readonly ChartKind[] = ['lines', 'bars', 'histogram']
const WITH_SERIES: readonly ChartKind[] = ['lines', 'bars']
const ROUND: readonly ChartKind[] = ['pie', 'donut']

const pixels = () => t('chart.unit.pixels')
const percent = () => t('chart.unit.percent')

/**
 * Size of a chart that does not follow its container, in pixels.
 */
const FIXED_SIZE = { width: 640, height: 300 }

/**
 * A share, set in percent.
 */
const share = (value: ChartValue) => Number(value) / 100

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
 * Value of a bound: a number, or none, read in the figures.
 */
const bound = (value: ChartValue) => (value === '' ? null : value)

/**
 * Scales of an axis.
 */
const SCALES: readonly Choice[] = [
  ['linear', () => t('chart.choice.linear')],
  ['log', () => t('chart.choice.log')],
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
      kinds: ['bars', 'funnel', ...ROUND],
      own: true,
      option: null,
      control: {
        type: 'choice',
        fallback: 'auto',
        choices: [
          ['auto', () => t('chart.choice.auto')],
          ['given', () => t('chart.choice.as_rows')],
          ['value', () => t('chart.choice.greatest_first')],
        ],
      },
    },
    {
      name: 'best',
      label: () => t('chart.setting.best'),
      kinds: ['ranks'],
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
          ['values', () => t('chart.choice.in_values')],
          ['shares', () => t('chart.choice.in_shares')],
        ],
      },
    },
    {
      name: 'direction',
      label: () => t('chart.setting.direction'),
      kinds: ['bars', 'funnel'],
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
const LINES: SettingGroup = {
  id: 'lines',
  label: () => t('chart.group.lines'),
  settings: [
    {
      name: 'line.curve',
      label: () => t('chart.setting.line_curve'),
      help: () => t('chart.help.line_curve'),
      kinds: ['lines'],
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
      kinds: ['lines', 'radar'],
      control: { type: 'number', fallback: 2, min: 1, max: 6, unit: pixels },
    },
    {
      name: 'line.points',
      label: () => t('chart.setting.line_points'),
      help: () => t('chart.help.line_points'),
      kinds: ['lines', 'radar'],
      control: {
        type: 'choice',
        fallback: 'none',
        choices: [
          ['none', () => t('chart.choice.none')],
          ['all', () => t('chart.choice.all_points')],
        ],
      },
    },
    {
      name: 'area',
      label: () => t('chart.setting.area'),
      help: () => t('chart.help.area'),
      kinds: ['lines'],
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
      name: 'areaOpacity',
      label: () => t('chart.setting.area_opacity'),
      help: () => t('chart.help.area_opacity'),
      kinds: ['lines', 'radar'],
      option: share,
      control: { type: 'number', fallback: 25, min: 0, max: 100, unit: percent },
    },
    {
      name: 'absent',
      label: () => t('chart.setting.absent'),
      help: () => t('chart.help.absent'),
      kinds: ['lines', 'radar'],
      control: {
        type: 'choice',
        fallback: 'cut',
        choices: [
          ['cut', () => t('chart.choice.cut_line')],
          ['zero', () => t('chart.choice.at_zero')],
          ['join', () => t('chart.choice.joined')],
          ['dashed', () => t('chart.choice.dashed')],
        ],
      },
    },
    {
      name: 'edges',
      label: () => t('chart.setting.edges'),
      help: () => t('chart.help.edges'),
      kinds: ['lines'],
      option: (value) => (value === true ? 'extent' : 'full'),
      control: { type: 'switch', fallback: true },
    },
  ],
}

/**
 * Settings of the bars.
 */
const BARS: SettingGroup = {
  id: 'bars',
  label: () => t('chart.group.bars'),
  settings: [
    {
      name: 'bar.radius',
      label: () => t('chart.setting.bar_radius'),
      help: () => t('chart.help.bar_radius'),
      kinds: ['bars', 'histogram', 'funnel'],
      control: { type: 'number', fallback: 1, min: 0, max: 8, unit: pixels },
    },
    {
      name: 'bar.maxWidth',
      label: () => t('chart.setting.bar_width'),
      help: () => t('chart.help.bar_width'),
      kinds: ['bars'],
      control: { type: 'number', fallback: 40, min: 8, max: 80, unit: pixels },
    },
  ],
}

/**
 * Settings of the pies and of the donuts.
 */
const PIES: SettingGroup = {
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
      name: 'pie.content',
      label: () => t('chart.setting.pie_content'),
      help: () => t('chart.help.pie_content'),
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
      name: 'pie.others.share',
      label: () => t('chart.setting.pie_others_share'),
      help: () => t('chart.help.pie_others_share'),
      kinds: ROUND,
      option: share,
      control: { type: 'number', fallback: 2, min: 0, max: 20, unit: percent },
    },
    {
      name: 'pie.others.count',
      label: () => t('chart.setting.pie_others_count'),
      help: () => t('chart.help.pie_others_count'),
      kinds: ROUND,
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
      name: 'histogram.classes',
      label: () => t('chart.setting.classes'),
      help: () => t('chart.help.classes'),
      kinds: ['histogram'],
      when: ({ value }) => value('bins.width') === '',
      control: { type: 'number', fallback: 20, min: 2, max: 100 },
    },
    {
      name: 'histogram.empty',
      label: () => t('chart.setting.classes_empty'),
      help: () => t('chart.help.classes_empty'),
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
const FLOWS: SettingGroup = {
  id: 'flows',
  label: () => t('chart.group.flows'),
  settings: [
    {
      name: 'flows.gap',
      label: () => t('chart.setting.flows_gap'),
      help: () => t('chart.help.flows_gap'),
      kinds: ['flows'],
      control: { type: 'number', fallback: 0, min: 0, max: 12, unit: pixels },
    },
    {
      name: 'flows.bend',
      label: () => t('chart.setting.flows_bend'),
      help: () => t('chart.help.flows_bend'),
      kinds: ['flows'],
      option: share,
      control: { type: 'number', fallback: 70, min: 0, max: 100, unit: percent },
    },
    {
      name: 'flows.outline',
      label: () => t('chart.setting.flows_outline'),
      help: () => t('chart.help.flows_outline'),
      kinds: ['flows'],
      control: { type: 'number', fallback: 1, min: 0, max: 4, unit: pixels },
    },
    {
      name: 'flows.nodeGap',
      label: () => t('chart.setting.flows_node_gap'),
      kinds: ['flows'],
      control: { type: 'number', fallback: 18, min: 4, max: 40, unit: pixels },
    },
    {
      name: 'flows.nodeWidth',
      label: () => t('chart.setting.flows_node_width'),
      kinds: ['flows'],
      control: { type: 'number', fallback: 12, min: 4, max: 40, unit: pixels },
    },
    {
      name: 'flows.opacity',
      label: () => t('chart.setting.flows_opacity'),
      kinds: ['flows'],
      option: share,
      control: { type: 'number', fallback: 45, min: 10, max: 100, unit: percent },
    },
  ],
}

/**
 * Settings of the rankings.
 */
const RANKS: SettingGroup = {
  id: 'ranks',
  label: () => t('chart.group.ranks'),
  settings: [
    {
      name: 'ranks.top',
      label: () => t('chart.setting.ranks_top'),
      help: () => t('chart.help.ranks_top'),
      kinds: ['ranks'],
      control: { type: 'number', fallback: 0, min: 0, max: 50 },
    },
    {
      name: 'ranks.width',
      label: () => t('chart.setting.line_width'),
      kinds: ['ranks'],
      control: { type: 'number', fallback: 3, min: 1, max: 12, unit: pixels },
    },
    {
      name: 'ranks.bend',
      label: () => t('chart.setting.ranks_bend'),
      help: () => t('chart.help.ranks_bend'),
      kinds: ['ranks'],
      option: share,
      control: { type: 'number', fallback: 50, min: 0, max: 100, unit: percent },
    },
    {
      name: 'ranks.names',
      label: () => t('chart.setting.ranks_names'),
      help: () => t('chart.help.ranks_names'),
      kinds: ['ranks'],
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
      name: 'ranks.fade',
      label: () => t('chart.setting.ranks_fade'),
      help: () => t('chart.help.ranks_fade'),
      kinds: ['ranks'],
      control: { type: 'switch', fallback: true },
    },
    {
      name: 'ranks.gap',
      label: () => t('chart.setting.ranks_gap'),
      help: () => t('chart.help.ranks_gap'),
      kinds: ['ranks'],
      control: { type: 'switch', fallback: false },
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
      option: bound,
      control: { type: 'bound', fallback: '' },
    },
    {
      name: 'axes.y.max',
      label: () => t('chart.setting.y_max'),
      kinds: [...ON_AXES, 'radar'],
      own: true,
      option: bound,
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
      option: bound,
      control: { type: 'bound', fallback: '' },
    },
    {
      name: 'axes.x.max',
      label: () => t('chart.setting.x_max'),
      kinds: WITH_SERIES,
      own: true,
      when: ({ numericX }) => numericX,
      option: bound,
      control: { type: 'bound', fallback: '' },
    },
    {
      name: 'axes.x.scale',
      label: () => t('chart.setting.x_scale'),
      kinds: ['lines'],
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
      name: 'axes.x.labels.maxSize',
      label: () => t('chart.setting.max_size'),
      help: () => t('chart.help.max_size'),
      kinds: ON_AXES,
      control: { type: 'number', fallback: 90, min: 30, max: 300, unit: pixels },
    },
    {
      name: 'axes.y.zero',
      label: () => t('chart.setting.zero'),
      help: () => t('chart.help.zero'),
      kinds: ['lines'],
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
      kinds: [...WITH_SERIES, 'radar', ...ROUND],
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
      name: 'legend.single',
      label: () => t('chart.setting.legend_single'),
      help: () => t('chart.help.legend_single'),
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
      name: 'title.size',
      label: () => t('chart.setting.title_size'),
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
      control: { type: 'color', fallback: '' },
    },
    {
      name: 'subtitle.align',
      label: () => t('chart.setting.subtitle_align'),
      control: { type: 'choice', fallback: 'left', choices: SIDES },
    },
    {
      name: 'subtitle.size',
      label: () => t('chart.setting.subtitle_size'),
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
        fallback: 'group',
        choices: [
          ['group', () => t('chart.choice.everywhere')],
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
      kinds: [...WITH_SERIES, 'radar', 'ranks'],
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
      name: 'tooltip.order',
      label: () => t('chart.setting.tooltip_order'),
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
      name: 'tooltip.tone',
      label: () => t('chart.setting.tooltip_tone'),
      control: {
        type: 'choice',
        fallback: 'dark',
        choices: [
          ['dark', () => t('chart.choice.dark')],
          ['surface', () => t('chart.choice.as_page')],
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
        fallback: 'bars',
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
      name: 'legible',
      label: () => t('chart.setting.legible'),
      help: () => t('chart.help.legible'),
      preferences: true,
      kinds: ON_AXES,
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
    groups: [ARRANGEMENT, LINES, BARS, PIES, HISTOGRAM, FLOWS, RANKS, FUNNEL],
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
