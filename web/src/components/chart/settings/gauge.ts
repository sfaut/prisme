/**
 * Settings of the gauges and of the radial bars.
 */

import { i18n } from '@/i18n'

import type { ChartKind } from './kinds'
import { degrees, orAuto, orZero, percent, type SettingGroup, share } from './setting'
import { zonesOf } from './zones'

const t = i18n.global.t

/**
 * Kinds drawn on a dial.
 */
const DIALS: readonly ChartKind[] = ['gauge', 'radial']

/**
 * Dial, its bounds and what it marks.
 */
export const GAUGE: SettingGroup = {
  id: 'gauge',
  label: () => t('chart.group.gauge'),
  settings: [
    {
      name: 'gauge.min',
      label: () => t('chart.setting.gauge_min'),
      kinds: DIALS,
      own: true,
      option: orZero,
      control: { type: 'bound', fallback: '' },
    },
    {
      name: 'gauge.max',
      label: () => t('chart.setting.gauge_max'),
      help: () => t('chart.help.gauge_max'),
      kinds: DIALS,
      own: true,
      option: orAuto,
      control: { type: 'bound', fallback: '' },
    },
    {
      name: 'gauge.targets',
      label: () => t('chart.setting.gauge_target'),
      kinds: DIALS,
      own: true,
      option: (value) => (value === '' ? [] : [{ at: value }]),
      control: { type: 'bound', fallback: '', absent: true },
    },
    {
      name: 'gauge.zones',
      label: () => t('chart.setting.gauge_zones'),
      kinds: DIALS,
      own: true,
      option: (value, context) =>
        zonesOf(value as string[], Number(orZero(context.value('gauge.min')))),
      control: { type: 'zones', fallback: [] },
    },
    {
      name: 'gauge.shape',
      label: () => t('chart.setting.gauge_shape'),
      kinds: ['gauge'],
      control: {
        type: 'choice',
        fallback: 'arc',
        choices: [
          ['arc', () => t('chart.choice.arc')],
          ['needle', () => t('chart.choice.needle')],
        ],
      },
    },
    {
      name: 'gauge.sweep',
      label: () => t('chart.setting.gauge_sweep'),
      help: () => t('chart.help.gauge_sweep'),
      kinds: DIALS,
      control: { type: 'number', fallback: 270, min: 90, max: 360, unit: degrees },
    },
    {
      name: 'gauge.thickness',
      label: () => t('chart.setting.line_width'),
      help: () => t('chart.help.gauge_thickness'),
      kinds: DIALS,
      option: (value) => (value === 0 ? 'auto' : share(value)),
      control: { type: 'number', fallback: 0, min: 0, max: 95, unit: percent },
    },
    {
      name: 'gauge.rounded',
      label: () => t('chart.setting.gauge_rounded'),
      kinds: DIALS,
      control: { type: 'switch', fallback: false },
    },
    {
      name: 'gauge.ticks',
      label: () => t('chart.setting.gauge_ticks'),
      kinds: DIALS,
      control: { type: 'switch', fallback: false },
    },
    {
      name: 'gauge.value',
      label: () => t('chart.setting.gauge_value'),
      kinds: ['gauge'],
      control: { type: 'switch', fallback: true },
    },
  ],
}
