/**
 * Settings of the units and of the waffle: what a mark is, what it counts, and how the marks stand
 * together. An arrangement shows its own settings alone.
 */

import { i18n } from '@/i18n'

import type { ChartKind } from './kinds'
import {
  type Choice,
  orAuto,
  percent,
  type SettingContext,
  type SettingGroup,
  share,
  degrees,
  zeroAs,
} from './setting'

const t = i18n.global.t

/**
 * Kinds made of units.
 */
const UNITS: readonly ChartKind[] = ['unit', 'waffle']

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
    layouts.includes(kind === 'waffle' ? 'grid' : String(value('unit.layout')))

/**
 * Tells whether a setting serves an arrangement that is drawn whole, its parts one after another.
 */
const together = (context: SettingContext) => !inLayouts('groups', 'columns')(context)

/**
 * Tells whether a setting serves a shape of the marks.
 *
 * @param shape Shape.
 */
const withShape =
  (shape: string) =>
  ({ value }: SettingContext) =>
    value('unit.shape') === shape

/**
 * Do the marks count shares?
 */
const ofShares = ({ kind, value }: SettingContext) =>
  kind === 'waffle' || value('unit.by') === 'share'

/**
 * Outline typed, `null` as long as it is empty.
 *
 * @param name Setting that holds it.
 * @param context Other settings.
 */
function outline(name: string, { value }: Pick<SettingContext, 'value'>) {
  const path = String(value(`${name}.path`)).trim()
  const side = Number(value(`${name}.size`))
  return path === '' ? null : { path, viewBox: [0, 0, side, side] }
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
  id: 'unit',
  label: () => t('chart.group.unit'),
  settings: [
    {
      name: 'unit.shape',
      label: () => t('chart.setting.unit_shape'),
      help: () => t('chart.help.unit_shape'),
      kinds: UNITS,
      option: (value, context) => {
        const usual = context.kind === 'waffle' ? 'square' : 'circle'
        if (value === 'path') return outline('unit.shape', context) ?? usual
        if (value !== 'image') return value === 'auto' ? usual : value
        const image = context.value('unit.shape.image')
        return image === '' ? usual : { image, tinted: context.value('unit.shape.tinted') }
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
      name: 'unit.shape.path',
      label: () => t('chart.setting.unit_path'),
      help: () => t('chart.help.unit_path'),
      kinds: UNITS,
      when: withShape('path'),
      option: null,
      control: { type: 'text', fallback: '', longest: LONGEST_PATH },
    },
    {
      name: 'unit.shape.size',
      label: () => t('chart.setting.unit_path_size'),
      help: () => t('chart.help.unit_path_size'),
      kinds: UNITS,
      when: withShape('path'),
      option: null,
      control: { type: 'number', fallback: 24, min: 1, max: 10000 },
    },
    {
      name: 'unit.shape.image',
      label: () => t('chart.setting.unit_image'),
      help: () => t('chart.help.unit_image'),
      kinds: UNITS,
      when: withShape('image'),
      option: null,
      control: { type: 'image', fallback: '' },
    },
    {
      name: 'unit.shape.tinted',
      label: () => t('chart.setting.unit_tinted'),
      help: () => t('chart.help.unit_tinted'),
      kinds: UNITS,
      when: withShape('image'),
      option: null,
      control: { type: 'switch', fallback: true },
    },
    {
      name: 'unit.gap',
      label: () => t('chart.setting.unit_gap'),
      kinds: UNITS,
      option: share,
      control: { type: 'number', fallback: 15, min: 0, max: 90, unit: percent },
    },
    {
      name: 'unit.layout',
      label: () => t('chart.setting.unit_layout'),
      kinds: ['unit'],
      option: (value, context) =>
        value === 'path' ? (outline('unit.layout', context) ?? 'grid') : value,
      control: {
        type: 'choice',
        fallback: 'grid',
        choices: [
          ['grid', () => t('chart.choice.grid')],
          ['half-circle', () => t('chart.choice.half_circle')],
          ['circle', () => t('chart.choice.around')],
          ['groups', () => t('chart.choice.groups')],
          ['columns', () => t('chart.choice.columns')],
          ['funnel', () => t('chart.choice.funnel')],
          ...OUTLINES,
        ],
      },
    },
    {
      name: 'unit.layout.path',
      label: () => t('chart.setting.unit_path'),
      help: () => t('chart.help.unit_path'),
      kinds: ['unit'],
      when: inLayouts('path'),
      option: null,
      control: { type: 'text', fallback: '', longest: LONGEST_PATH },
    },
    {
      name: 'unit.layout.size',
      label: () => t('chart.setting.unit_path_size'),
      help: () => t('chart.help.unit_path_size'),
      kinds: ['unit'],
      when: inLayouts('path'),
      option: null,
      control: { type: 'number', fallback: 24, min: 1, max: 10000 },
    },
    {
      name: 'unit.fill',
      label: () => t('chart.setting.unit_fill'),
      help: () => t('chart.help.unit_fill'),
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
      name: 'unit.marksPerRow',
      label: () => t('chart.setting.unit_marks_per_row'),
      help: () => t('chart.help.unit_zero'),
      kinds: UNITS,
      when: inLayouts('grid', 'columns'),
      option: zeroAs('auto'),
      control: { type: 'number', fallback: 0, min: 0, max: 200 },
    },
    {
      name: 'unit.partsPerRow',
      label: () => t('chart.setting.unit_parts_per_row'),
      help: () => t('chart.help.unit_zero'),
      kinds: ['unit'],
      when: inLayouts('groups', 'columns'),
      option: zeroAs('auto'),
      control: { type: 'number', fallback: 0, min: 0, max: 50 },
    },
    {
      name: 'unit.names',
      label: () => t('chart.setting.unit_names'),
      kinds: ['unit'],
      when: inLayouts('groups', 'columns'),
      control: { type: 'switch', fallback: true },
    },
    {
      name: 'unit.sweep',
      label: () => t('chart.setting.unit_sweep'),
      help: () => t('chart.help.unit_zero'),
      kinds: ['unit'],
      when: inLayouts('circle', 'half-circle'),
      option: zeroAs('auto'),
      control: { type: 'number', fallback: 0, min: 0, max: 360, unit: degrees },
    },
    {
      name: 'unit.hole',
      label: () => t('chart.setting.unit_hole'),
      help: () => t('chart.help.unit_hole'),
      kinds: ['unit'],
      when: inLayouts('circle', 'half-circle'),
      option: (value) => (value === '' ? 'auto' : Math.min(90, Math.max(0, Number(value))) / 100),
      control: { type: 'bound', fallback: '' },
    },
    {
      name: 'unit.rows',
      label: () => t('chart.setting.unit_rows'),
      help: () => t('chart.help.unit_rows'),
      kinds: ['unit'],
      when: inLayouts('circle', 'half-circle'),
      option: zeroAs('auto'),
      control: { type: 'number', fallback: 0, min: 0, max: 100 },
    },
    {
      name: 'unit.neckWidth',
      label: () => t('chart.setting.unit_neck_width'),
      kinds: ['unit'],
      when: inLayouts('funnel'),
      option: share,
      control: { type: 'number', fallback: 28, min: 2, max: 100, unit: percent },
    },
    {
      name: 'unit.neckHeight',
      label: () => t('chart.setting.unit_neck_height'),
      kinds: ['unit'],
      when: inLayouts('funnel'),
      option: share,
      control: { type: 'number', fallback: 40, min: 0, max: 95, unit: percent },
    },
    {
      name: 'unit.rotation',
      label: () => t('chart.setting.unit_rotation'),
      kinds: ['unit'],
      when: (context) => together(context) && !inLayouts('grid')(context),
      control: { type: 'number', fallback: 0, min: -360, max: 360, unit: degrees },
    },
    {
      name: 'unit.by',
      label: () => t('chart.setting.unit_by'),
      kinds: ['unit'],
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
      name: 'unit.perMark',
      label: () => t('chart.setting.unit_per_mark'),
      help: () => t('chart.help.unit_per_mark'),
      kinds: ['unit'],
      own: true,
      when: (context) => !ofShares(context),
      option: orAuto,
      control: { type: 'bound', fallback: '', min: 0 },
    },
    {
      name: 'unit.maxMarks',
      label: () => t('chart.setting.unit_max_marks'),
      help: () => t('chart.help.unit_max_marks'),
      kinds: ['unit'],
      when: (context) => !ofShares(context),
      control: { type: 'number', fallback: 400, min: 10, max: 5000 },
    },
    {
      name: 'unit.marks',
      label: () => t('chart.setting.unit_marks'),
      kinds: UNITS,
      when: ofShares,
      control: { type: 'number', fallback: 100, min: 4, max: 5000 },
    },
    {
      name: 'unit.whole',
      label: () => t('chart.setting.unit_whole'),
      help: () => t('chart.help.unit_whole'),
      kinds: UNITS,
      own: true,
      option: orAuto,
      control: { type: 'bound', fallback: '', min: 0 },
    },
  ],
}
