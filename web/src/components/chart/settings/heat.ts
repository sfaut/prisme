/**
 * Settings of the heatmaps and of the calendars.
 */

import { i18n } from '@/i18n'

import type { ChartKind } from './kinds'
import { bound, orZero, pixels, type SettingGroup } from './setting'

const t = i18n.global.t

/**
 * Kinds whose cells tell their figure by a color.
 */
const HEATED: readonly ChartKind[] = ['heatmap', 'calendar']

/**
 * Cells and their colors.
 */
export const HEAT: SettingGroup = {
  id: 'heat',
  label: () => t('chart.group.heat'),
  settings: [
    {
      name: 'heat.shape',
      label: () => t('chart.setting.heat_shape'),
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
      name: 'heat.stretch',
      label: () => t('chart.setting.heat_stretch'),
      help: () => t('chart.help.heat_stretch'),
      kinds: ['heatmap'],
      control: { type: 'switch', fallback: false },
    },
    {
      name: 'heat.gap',
      label: () => t('chart.setting.heat_gap'),
      kinds: HEATED,
      control: { type: 'number', fallback: 2, min: 0, max: 20, unit: pixels },
    },
    {
      name: 'heat.radius',
      label: () => t('chart.setting.bar_radius'),
      kinds: HEATED,
      when: ({ value }) => value('heat.shape') === 'square',
      control: { type: 'number', fallback: 2, min: 0, max: 20, unit: pixels },
    },
    {
      name: 'heat.scale',
      label: () => t('chart.setting.heat_scale'),
      help: () => t('chart.help.heat_scale'),
      kinds: HEATED,
      control: {
        type: 'choice',
        fallback: 'auto',
        choices: [
          ['auto', () => t('chart.choice.by_values')],
          ['one', () => t('chart.choice.one_color')],
          ['two', () => t('chart.choice.two_colors')],
        ],
      },
    },
    {
      name: 'heat.color',
      label: () => t('chart.setting.heat_color'),
      kinds: HEATED,
      control: { type: 'color', fallback: '', automatic: 'palette' },
    },
    {
      name: 'heat.under',
      label: () => t('chart.setting.heat_under'),
      kinds: HEATED,
      when: ({ value }) => value('heat.scale') !== 'one',
      control: { type: 'color', fallback: '' },
    },
    {
      name: 'heat.middle',
      label: () => t('chart.setting.heat_middle'),
      kinds: HEATED,
      own: true,
      when: ({ value }) => value('heat.scale') !== 'one',
      option: orZero,
      control: { type: 'bound', fallback: '' },
    },
    {
      name: 'heat.steps',
      label: () => t('chart.setting.heat_steps'),
      help: () => t('chart.help.heat_steps'),
      kinds: HEATED,
      control: { type: 'number', fallback: 0, min: 0, max: 12 },
    },
    {
      name: 'heat.min',
      label: () => t('chart.setting.heat_min'),
      kinds: HEATED,
      own: true,
      option: bound,
      control: { type: 'bound', fallback: '' },
    },
    {
      name: 'heat.max',
      label: () => t('chart.setting.heat_max'),
      help: () => t('chart.help.heat_max'),
      kinds: HEATED,
      own: true,
      option: bound,
      control: { type: 'bound', fallback: '' },
    },
    {
      name: 'heat.figures',
      path: 'valueLabels.show',
      label: () => t('chart.setting.heat_figures'),
      kinds: HEATED,
      option: (value) => (value === true ? 'all' : 'none'),
      control: { type: 'switch', fallback: false },
    },
  ],
}
