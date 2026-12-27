/**
 * Settings of the heatmaps and of the calendars.
 */

import { i18n } from '@/i18n'

import type { ChartKind } from './kinds'
import { orAuto, orZero, pixels, type SettingGroup, zeroAs } from './setting'

const t = i18n.global.t

/**
 * Kinds whose cells tell their figure by a color.
 */
const HEATED: readonly ChartKind[] = ['heatmap', 'calendar']

/**
 * Values of Abscisse for the two colors.
 */
const DIVERGING: Record<string, boolean | 'auto'> = { auto: 'auto', always: true, never: false }

/**
 * Cells and their colors.
 */
export const HEATMAP: SettingGroup = {
  id: 'heatmap',
  label: () => t('chart.group.heatmap'),
  settings: [
    {
      name: 'heatmap.shape',
      label: () => t('chart.setting.heatmap_shape'),
      kinds: HEATED,
      control: {
        type: 'choice',
        fallback: 'square',
        choices: [
          ['square', () => t('chart.choice.square')],
          ['circle', () => t('chart.choice.disc')],
          ['diamond', () => t('chart.choice.diamond')],
          ['hexagon', () => t('chart.choice.hexagon')],
        ],
      },
    },
    {
      name: 'heatmap.stretched',
      label: () => t('chart.setting.heatmap_stretched'),
      help: () => t('chart.help.heatmap_stretched'),
      kinds: ['heatmap'],
      control: { type: 'switch', fallback: false },
    },
    {
      name: 'heatmap.gap',
      label: () => t('chart.setting.heatmap_gap'),
      kinds: HEATED,
      control: { type: 'number', fallback: 2, min: 0, max: 20, unit: pixels },
    },
    {
      name: 'heatmap.cornerRadius',
      label: () => t('chart.setting.corner_radius'),
      kinds: HEATED,
      when: ({ value }) => value('heatmap.shape') === 'square',
      control: { type: 'number', fallback: 2, min: 0, max: 20, unit: pixels },
    },
    {
      name: 'heatmap.diverging',
      label: () => t('chart.setting.heatmap_diverging'),
      help: () => t('chart.help.heatmap_diverging'),
      kinds: HEATED,
      option: (value) => DIVERGING[String(value)],
      control: {
        type: 'choice',
        fallback: 'auto',
        choices: [
          ['auto', () => t('chart.choice.by_values')],
          ['never', () => t('chart.choice.one_color')],
          ['always', () => t('chart.choice.two_colors')],
        ],
      },
    },
    {
      name: 'heatmap.color',
      label: () => t('chart.setting.heatmap_color'),
      kinds: HEATED,
      option: orAuto,
      control: { type: 'color', fallback: '', automatic: 'palette' },
    },
    {
      name: 'heatmap.colorBelow',
      label: () => t('chart.setting.heatmap_color_below'),
      kinds: HEATED,
      when: ({ value }) => value('heatmap.diverging') !== 'never',
      option: orAuto,
      control: { type: 'color', fallback: '' },
    },
    {
      name: 'heatmap.midpoint',
      label: () => t('chart.setting.heatmap_midpoint'),
      kinds: HEATED,
      own: true,
      when: ({ value }) => value('heatmap.diverging') !== 'never',
      option: orZero,
      control: { type: 'bound', fallback: '' },
    },
    {
      name: 'heatmap.shades',
      label: () => t('chart.setting.heatmap_shades'),
      help: () => t('chart.help.heatmap_shades'),
      kinds: HEATED,
      option: zeroAs('auto'),
      control: { type: 'number', fallback: 0, min: 0, max: 12 },
    },
    {
      name: 'heatmap.min',
      label: () => t('chart.setting.heatmap_min'),
      kinds: HEATED,
      own: true,
      option: orAuto,
      control: { type: 'bound', fallback: '' },
    },
    {
      name: 'heatmap.max',
      label: () => t('chart.setting.heatmap_max'),
      help: () => t('chart.help.heatmap_max'),
      kinds: HEATED,
      own: true,
      option: orAuto,
      control: { type: 'bound', fallback: '' },
    },
    {
      name: 'heatmap.figures',
      path: 'valueLabels.show',
      label: () => t('chart.setting.heatmap_figures'),
      kinds: HEATED,
      option: (value) => (value === true ? 'all' : 'none'),
      control: { type: 'switch', fallback: false },
    },
  ],
}
