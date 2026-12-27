/**
 * Settings of the units and of the waffle: what a mark is, what it counts, and how the marks stand
 * together. An arrangement shows its own settings alone.
 */

import { i18n } from '@/i18n'

import type { ChartKind } from './kinds'
import {
  type Choice,
  orZero,
  percent,
  type SettingContext,
  type SettingGroup,
  share,
  degrees,
} from './setting'

const t = i18n.global.t

/**
 * Kinds made of units.
 */
const UNITS: readonly ChartKind[] = ['units', 'waffle']

/**
 * Longest outline, in characters.
 */
const LONGEST_PATH = 5000

/**
 * Tells whether a setting serves some arrangements; a waffle is a grid.
 *
 * @param layouts Arrangements.
 */
const inLayouts =
  (...layouts: string[]) =>
  ({ kind, value }: SettingContext) =>
    layouts.includes(kind === 'waffle' ? 'grid' : String(value('units.layout')))

/**
 * Tells whether a setting serves an arrangement that is drawn whole, its parts one after another.
 */
const together = (context: SettingContext) => !inLayouts('groups', 'columns')(context)

/**
 * Tells whether a setting serves a kind of mark.
 *
 * @param mark Mark.
 */
const withMark =
  (mark: string) =>
  ({ value }: SettingContext) =>
    value('units.mark') === mark

/**
 * Do the marks count shares?
 */
const ofShares = ({ kind, value }: SettingContext) =>
  kind === 'waffle' || value('units.count') === 'share'

/**
 * Outline typed, `null` as long as it is empty.
 *
 * @param name Setting that holds it.
 * @param context Other settings.
 */
function outline(name: string, { value }: Pick<SettingContext, 'value'>) {
  const path = String(value(`${name}.path`)).trim()
  const side = Number(value(`${name}.size`))
  return path === '' ? null : { path, box: [0, 0, side, side] }
}

/**
 * Outlines that Abscisse draws, as marks and as arrangements.
 */
const OUTLINES: readonly Choice[] = [
  ['triangle', () => t('chart.choice.triangle')],
  ['diamond', () => t('chart.choice.diamond')],
  ['hexagon', () => t('chart.choice.hexagon')],
  ['star', () => t('chart.choice.star')],
  ['heart', () => t('chart.choice.heart')],
  ['drop', () => t('chart.choice.drop')],
  ['house', () => t('chart.choice.house')],
  ['person', () => t('chart.choice.person')],
  ['tree', () => t('chart.choice.tree')],
  ['bolt', () => t('chart.choice.bolt')],
  ['path', () => t('chart.choice.own_path')],
]

/**
 * Marks, what they count and their arrangement.
 */
export const UNIT: SettingGroup = {
  id: 'units',
  label: () => t('chart.group.units'),
  settings: [
    {
      name: 'units.mark',
      label: () => t('chart.setting.units_mark'),
      help: () => t('chart.help.units_mark'),
      kinds: UNITS,
      option: (value, context) => {
        const usual = context.kind === 'waffle' ? 'square' : 'circle'
        if (value === 'path') return outline('units.mark', context) ?? usual
        if (value !== 'image') return value === 'auto' ? usual : value
        const image = context.value('units.mark.image')
        return image === '' ? usual : { image, tint: context.value('units.mark.tint') }
      },
      control: {
        type: 'choice',
        fallback: 'auto',
        choices: [
          ['auto', () => t('chart.choice.auto')],
          ['circle', () => t('chart.choice.disc')],
          ['square', () => t('chart.choice.square')],
          ...OUTLINES,
          ['image', () => t('chart.choice.image')],
        ],
      },
    },
    {
      name: 'units.mark.path',
      label: () => t('chart.setting.units_path'),
      help: () => t('chart.help.units_path'),
      kinds: UNITS,
      when: withMark('path'),
      option: null,
      control: { type: 'text', fallback: '', longest: LONGEST_PATH },
    },
    {
      name: 'units.mark.size',
      label: () => t('chart.setting.units_path_size'),
      help: () => t('chart.help.units_path_size'),
      kinds: UNITS,
      when: withMark('path'),
      option: null,
      control: { type: 'number', fallback: 24, min: 1, max: 10000 },
    },
    {
      name: 'units.mark.image',
      label: () => t('chart.setting.units_image'),
      help: () => t('chart.help.units_image'),
      kinds: UNITS,
      when: withMark('image'),
      option: null,
      control: { type: 'image', fallback: '' },
    },
    {
      name: 'units.mark.tint',
      label: () => t('chart.setting.units_tint'),
      help: () => t('chart.help.units_tint'),
      kinds: UNITS,
      when: withMark('image'),
      option: null,
      control: { type: 'switch', fallback: true },
    },
    {
      name: 'units.gap',
      label: () => t('chart.setting.units_gap'),
      kinds: UNITS,
      option: share,
      control: { type: 'number', fallback: 15, min: 0, max: 90, unit: percent },
    },
    {
      name: 'units.layout',
      label: () => t('chart.setting.units_layout'),
      kinds: ['units'],
      option: (value, context) =>
        value === 'path' ? (outline('units.layout', context) ?? 'grid') : value,
      control: {
        type: 'choice',
        fallback: 'grid',
        choices: [
          ['grid', () => t('chart.choice.grid')],
          ['half', () => t('chart.choice.half_circle')],
          ['circle', () => t('chart.choice.around')],
          ['groups', () => t('chart.choice.groups')],
          ['columns', () => t('chart.choice.columns')],
          ['funnel', () => t('chart.choice.funnel')],
          ...OUTLINES,
        ],
      },
    },
    {
      name: 'units.layout.path',
      label: () => t('chart.setting.units_path'),
      help: () => t('chart.help.units_path'),
      kinds: ['units'],
      when: inLayouts('path'),
      option: null,
      control: { type: 'text', fallback: '', longest: LONGEST_PATH },
    },
    {
      name: 'units.layout.size',
      label: () => t('chart.setting.units_path_size'),
      help: () => t('chart.help.units_path_size'),
      kinds: ['units'],
      when: inLayouts('path'),
      option: null,
      control: { type: 'number', fallback: 24, min: 1, max: 10000 },
    },
    {
      name: 'units.fill',
      label: () => t('chart.setting.units_fill'),
      help: () => t('chart.help.units_fill'),
      kinds: UNITS,
      when: together,
      control: {
        type: 'choice',
        fallback: 'auto',
        choices: [
          ['auto', () => t('chart.choice.by_layout')],
          ['down', () => t('chart.choice.downwards')],
          ['up', () => t('chart.choice.upwards')],
          ['right', () => t('chart.choice.rightwards')],
        ],
      },
    },
    {
      name: 'units.columns',
      label: () => t('chart.setting.units_columns'),
      help: () => t('chart.help.units_zero'),
      kinds: UNITS,
      when: inLayouts('grid', 'columns'),
      control: { type: 'number', fallback: 0, min: 0, max: 200 },
    },
    {
      name: 'units.across',
      label: () => t('chart.setting.units_across'),
      help: () => t('chart.help.units_zero'),
      kinds: ['units'],
      when: inLayouts('groups', 'columns'),
      control: { type: 'number', fallback: 0, min: 0, max: 50 },
    },
    {
      name: 'units.names',
      label: () => t('chart.setting.units_names'),
      kinds: ['units'],
      when: inLayouts('groups', 'columns'),
      control: { type: 'switch', fallback: true },
    },
    {
      name: 'units.sweep',
      label: () => t('chart.setting.units_sweep'),
      help: () => t('chart.help.units_zero'),
      kinds: ['units'],
      when: inLayouts('circle', 'half'),
      control: { type: 'number', fallback: 0, min: 0, max: 360, unit: degrees },
    },
    {
      name: 'units.hole',
      label: () => t('chart.setting.units_hole'),
      help: () => t('chart.help.units_hole'),
      kinds: ['units'],
      when: inLayouts('circle', 'half'),
      option: (value) => (value === '' ? null : Math.min(90, Math.max(0, Number(value))) / 100),
      control: { type: 'bound', fallback: '' },
    },
    {
      name: 'units.rows',
      label: () => t('chart.setting.units_rows'),
      help: () => t('chart.help.units_rows'),
      kinds: ['units'],
      when: inLayouts('circle', 'half'),
      control: { type: 'number', fallback: 0, min: 0, max: 100 },
    },
    {
      name: 'units.neck',
      label: () => t('chart.setting.units_neck'),
      kinds: ['units'],
      when: inLayouts('funnel'),
      option: share,
      control: { type: 'number', fallback: 28, min: 2, max: 100, unit: percent },
    },
    {
      name: 'units.tube',
      label: () => t('chart.setting.units_tube'),
      kinds: ['units'],
      when: inLayouts('funnel'),
      option: share,
      control: { type: 'number', fallback: 40, min: 0, max: 95, unit: percent },
    },
    {
      name: 'units.turn',
      label: () => t('chart.setting.units_turn'),
      kinds: ['units'],
      when: (context) => together(context) && !inLayouts('grid')(context),
      control: { type: 'number', fallback: 0, min: -360, max: 360, unit: degrees },
    },
    {
      name: 'units.count',
      label: () => t('chart.setting.units_count'),
      kinds: ['units'],
      control: {
        type: 'choice',
        fallback: 'value',
        choices: [
          ['value', () => t('chart.choice.counted_values')],
          ['share', () => t('chart.choice.counted_shares')],
        ],
      },
    },
    {
      name: 'units.each',
      label: () => t('chart.setting.units_each'),
      help: () => t('chart.help.units_each'),
      kinds: ['units'],
      own: true,
      when: (context) => !ofShares(context),
      option: orZero,
      control: { type: 'bound', fallback: '', min: 0 },
    },
    {
      name: 'units.most',
      label: () => t('chart.setting.units_most'),
      help: () => t('chart.help.units_most'),
      kinds: ['units'],
      when: (context) => !ofShares(context),
      control: { type: 'number', fallback: 400, min: 10, max: 5000 },
    },
    {
      name: 'units.total',
      label: () => t('chart.setting.units_total'),
      kinds: UNITS,
      when: ofShares,
      control: { type: 'number', fallback: 100, min: 4, max: 5000 },
    },
    {
      name: 'units.whole',
      label: () => t('chart.setting.units_whole'),
      help: () => t('chart.help.units_whole'),
      kinds: UNITS,
      own: true,
      option: orZero,
      control: { type: 'bound', fallback: '', min: 0 },
    },
  ],
}
