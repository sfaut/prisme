/**
 * Values of the settings of a chart: read, changed, and turned into the options of Abscisse.
 *
 * Only what differs from the default is kept, so that a default changed later serves every chart
 * that did not choose. A saved value that its setting no longer accepts gives the default: the
 * server keeps what the page sends without knowing it.
 */

import type { ChartOptions } from 'abscisse'
import { colorsOf } from 'abscisse/palette'

import type { ChartPalette } from '@/api/generated/ChartPalette'
import type { ChartValue } from '@/api/generated/ChartValue'

import { type Setting, SETTINGS } from './catalog'
import type { ChartKind } from './kinds'
import { isImageAddress } from './markImage'
import { shadesOfPalette } from './palettes'
import { readZone } from './zones'

/**
 * Values changed, by the name of their setting.
 */
export type ChartValues = Record<string, ChartValue>

/**
 * Is a value one that a setting accepts?
 *
 * @param setting Setting.
 * @param value Value saved.
 */
function accepts({ control }: Setting, value: ChartValue): boolean {
  switch (control.type) {
    case 'switch':
      return typeof value === 'boolean'
    case 'number':
      return typeof value === 'number' && value >= control.min && value <= control.max
    case 'choice':
      return control.choices.some(([choice]) => choice === value)
    case 'several':
      return (
        Array.isArray(value) &&
        value.every((item) => control.choices.some(([choice]) => choice === item))
      )
    case 'color':
      return value === '' || /^#[0-9a-f]{6}$/i.test(String(value))
    case 'currency':
      return /^[A-Z]{3}$/.test(String(value))
    case 'image':
      return typeof value === 'string' && isImageAddress(value)
    case 'zones':
      return Array.isArray(value) && value.every((item) => readZone(item) !== null)
    case 'palette':
    case 'text':
      return typeof value === 'string'
    case 'bound':
      return (
        value === '' ||
        (typeof value === 'number' && (control.min === undefined || value > control.min))
      )
  }
}

/**
 * Value of a setting: the one chosen, or its default.
 *
 * @param setting Setting.
 * @param values Values changed.
 */
export function valueOf(setting: Setting, values: ChartValues): ChartValue {
  const value = values[setting.name]
  return value !== undefined && accepts(setting, value) ? value : setting.control.fallback
}

/**
 * Value of a setting, by its name.
 *
 * @param name Name of a setting of the catalog.
 * @param values Values changed.
 */
export function valueNamed(name: string, values: ChartValues): ChartValue {
  return valueOf(SETTINGS.get(name)!, values)
}

/**
 * Changes a setting. A value that is the one it would have without it is not kept.
 *
 * @param values Values changed so far.
 * @param setting Setting to change.
 * @param value New value.
 * @param below Values under these ones: those of the preferences for a chart, none for them.
 */
export function withValue(
  values: ChartValues,
  setting: Setting,
  value: ChartValue,
  below: ChartValues = {},
): ChartValues {
  const { [setting.name]: _former, ...others } = values
  const same = JSON.stringify(value) === JSON.stringify(valueOf(setting, below))
  return same ? others : { ...others, [setting.name]: value }
}

/**
 * Writes a value at its path in the options.
 *
 * @param options Options under construction.
 * @param path Path, `line.width`.
 * @param value Value.
 */
function put(options: Record<string, unknown>, path: string, value: unknown): void {
  const keys = path.split('.')
  const last = keys.pop()!
  let level = options
  for (const key of keys) {
    level = (level[key] ??= {}) as Record<string, unknown>
  }
  level[last] = value
}

/**
 * Options that make a kind of the interface from one of Abscisse.
 */
const MADE_BY: Partial<Record<ChartKind, Record<string, unknown>>> = {
  waffle: { 'units.count': 'share' },
  calendar: { 'heat.layout': 'calendar' },
}

/**
 * Makes the options of Abscisse from the settings.
 *
 * @param kind Kind of the chart.
 * @param values Values changed: those of the preferences, then those of the chart over them.
 * @param palettes Palettes of the user.
 */
export function chartOptions(
  kind: ChartKind,
  values: ChartValues,
  palettes: readonly ChartPalette[],
): ChartOptions {
  const palette = String(valueNamed('palette', values))
  const options: Record<string, unknown> = {
    colors: colorsOf(shadesOfPalette(palette, palettes)),
  }
  const context = { kind, value: (name: string) => valueNamed(name, values) }
  for (const setting of SETTINGS.values()) {
    const { name, kinds, option, path = name } = setting
    if (option === null || (kinds !== undefined && !kinds.includes(kind))) {
      continue
    }
    const value = valueOf(setting, values)
    put(options, path, option === undefined ? value : option(value, context))
  }
  for (const [path, value] of Object.entries(MADE_BY[kind] ?? {})) {
    put(options, path, value)
  }
  return options as ChartOptions
}
