/**
 * What a setting of the charts is: its name, its control, the kinds it serves, and what Abscisse
 * reads of it. `catalog.ts` gathers them all.
 */

import type { ChartValue } from '@/api/generated/ChartValue'
import { i18n } from '@/i18n'

import type { ChartKind } from './kinds'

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
  // A bound left empty is found by the chart, or, `absent`, is not drawn.
  | { type: 'bound'; fallback: ''; min?: number; absent?: true }
  | { type: 'text'; fallback: ''; longest?: number }
  | { type: 'image'; fallback: '' }
  | { type: 'zones'; fallback: string[] }
  // Without a color chosen, that of the texts, or the first of the palette.
  | { type: 'color'; fallback: ''; automatic?: 'palette' }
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
   * Kind of the chart.
   */
  kind: ChartKind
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
   * Makes the value of Abscisse from that of the setting, and from those of others; absent, the
   * same; `null`, not an option of Abscisse.
   */
  option?: ((value: ChartValue, context: Omit<SettingContext, 'numericX'>) => unknown) | null

  /**
   * Path in the options of Abscisse, when another setting has it as its name.
   */
  path?: string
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
 * Units of the numbers.
 */
export const pixels = () => t('chart.unit.pixels')
export const percent = () => t('chart.unit.percent')
export const degrees = () => t('chart.unit.degrees')

/**
 * A share, set in percent.
 */
export const share = (value: ChartValue) => Number(value) / 100

/**
 * What nothing is typed for, or no color chosen: Abscisse decides.
 */
export const orAuto = (value: ChartValue) => (value === '' ? 'auto' : value)

/**
 * A number whose 0 stands for a word of Abscisse: no limit, or its own choice.
 *
 * @param word Word given in place of 0.
 */
export const zeroAs = (word: 'all' | 'auto' | 'none') => (value: ChartValue) =>
  value === 0 ? word : value

/**
 * Value of a number that 0 stands for when nothing is typed.
 */
export const orZero = (value: ChartValue) => (value === '' ? 0 : value)
