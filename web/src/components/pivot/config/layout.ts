/**
 * Layout of the table of the Pivoteur: its form, its totals and subtotals,
 * the sorts of its axes, the widths of its columns and of its sections.
 */

import {
  type PivotAxis,
  type PivotSection,
  SECTION_WIDTH,
  VALUE_SORT,
  WITHOUT_TOTAL,
} from '../pivotConfig'
import type { PivotValueTarget } from '../pivotEngine'
import { measurePrecision } from './measures'
import type { PivotColumnWidth } from '@/api/generated/PivotColumnWidth'
import type { PivotConfig } from '@/api/generated/PivotConfig'
import type { PivotForm } from '@/api/generated/PivotForm'
import type { PivotLevel } from '@/api/generated/PivotLevel'

/**
 * Does an axis show its grand total?
 *
 * @param config Configuration.
 * @param axis Axis.
 */
export function hasGrandTotal(config: PivotConfig, axis: PivotAxis): boolean {
  return config[WITHOUT_TOTAL[axis]] !== true
}

/**
 * Configuration with lines in a form.
 *
 * @param config Configuration.
 * @param form Form of the lines.
 */
export function withForm(config: PivotConfig, form: PivotForm): PivotConfig {
  return { ...config, form }
}

/**
 * Configuration whose lines repeat the labels of their groups, or not.
 *
 * @param config Configuration.
 * @param repeat Do the lines repeat them?
 */
export function withRepeatedLabels(config: PivotConfig, repeat: boolean): PivotConfig {
  return { ...config, repeat_labels: repeat }
}

/**
 * Configuration where an axis shows its grand total, or not.
 *
 * @param config Configuration.
 * @param axis Axis.
 * @param shown Is it shown?
 */
export function withGrandTotal(config: PivotConfig, axis: PivotAxis, shown: boolean): PivotConfig {
  return { ...config, [WITHOUT_TOTAL[axis]]: !shown }
}

/**
 * Configuration where a level shows its subtotal, or not.
 *
 * @param config Configuration.
 * @param axis Axis of the level.
 * @param index Position of the level.
 * @param shown Is it shown?
 */
export function withSubtotal(
  config: PivotConfig,
  axis: PivotAxis,
  index: number,
  shown: boolean,
): PivotConfig {
  return {
    ...config,
    [axis]: config[axis].map((level, position) =>
      position === index ? { ...level, without_subtotal: !shown } : level,
    ),
  }
}

/**
 * Configuration where every level of an axis shows its subtotal, or none does.
 *
 * @param config Configuration.
 * @param axis Axis of the levels.
 * @param shown Are they shown?
 */
export function withAllSubtotals(
  config: PivotConfig,
  axis: PivotAxis,
  shown: boolean,
): PivotConfig {
  return {
    ...config,
    [axis]: config[axis].map((level) => ({ ...level, without_subtotal: !shown })),
  }
}

/**
 * Do these values name the same node and the same measure?
 *
 * @param a Target.
 * @param b Other target.
 */
export function sameTarget(a: PivotValueTarget, b: PivotValueTarget): boolean {
  return (
    a.measure === b.measure &&
    a.path.length === b.path.length &&
    a.path.every((value, index) => value === b.path[index])
  )
}

/**
 * Configuration after a click on the sort of a level: the level inverts its direction. When values
 * rank its axis, the click gives the axis back to its labels, in the direction they had.
 *
 * @param config Configuration.
 * @param axis Axis of the level.
 * @param index Position of the level.
 */
export function withLevelSort(config: PivotConfig, axis: PivotAxis, index: number): PivotConfig {
  if (config[VALUE_SORT[axis]] !== undefined) {
    return { ...config, [VALUE_SORT[axis]]: undefined }
  }
  return {
    ...config,
    [axis]: config[axis].map((level, position) =>
      position === index ? { ...level, descending: !level.descending } : level,
    ),
  }
}

/**
 * Configuration after a click on the sort of a node of the other axis, as in the grid: ascending,
 * then descending, then none.
 *
 * @param config Configuration.
 * @param axis Axis the values rank.
 * @param target Node and measure of the values.
 */
export function withValueSort(
  config: PivotConfig,
  axis: PivotAxis,
  target: PivotValueTarget,
): PivotConfig {
  const current = config[VALUE_SORT[axis]]
  const again = current !== undefined && sameTarget(current, target)
  const next = again && current.descending ? undefined : { ...target, descending: again }
  return { ...config, [VALUE_SORT[axis]]: next }
}

/**
 * Do two lists of levels group the rows in the same way? Their names and directions apart.
 *
 * @param a Levels.
 * @param b Other levels.
 */
function sameLevels(a: PivotLevel[], b: PivotLevel[]): boolean {
  return (
    a.length === b.length &&
    a.every(
      (level, index) =>
        level.column === b[index]?.column &&
        level.precision === b[index]?.precision &&
        JSON.stringify(level.classes) === JSON.stringify(b[index]?.classes),
    )
  )
}

/**
 * Keeps the sorts by values and the widths of the columns of values that still read the same
 * values after a change of the zones: a column ranks the lines and keeps its width as long as the
 * levels of the columns stay, and follows its measure; a line ranks the columns as long as the
 * levels of the rows stay, by the first measure.
 *
 * @param before Configuration before the change.
 * @param after Configuration after the change.
 */
export function withFollowedTargets(before: PivotConfig, after: PivotConfig): PivotConfig {
  const followed = (index: number) => {
    const measure = before.measures[index]
    return after.measures.findIndex(
      (item) =>
        item.aggregate === measure?.aggregate &&
        item.column === measure?.column &&
        measurePrecision(item) === measurePrecision(measure),
    )
  }
  const columns = sameLevels(before.columns, after.columns)
  const lines = before.sort_lines
  const measure = lines === undefined ? -1 : followed(lines.measure)
  const widths = (columns ? (before.column_widths ?? []) : []).flatMap(
    (width): PivotColumnWidth[] => {
      const moved = followed(width.measure)
      return moved >= 0 ? [{ ...width, measure: moved }] : []
    },
  )
  return {
    ...after,
    sort_lines: lines && measure >= 0 && columns ? { ...lines, measure } : undefined,
    sort_columns:
      after.measures.length > 0 && sameLevels(before.rows, after.rows)
        ? before.sort_columns
        : undefined,
    column_widths: widths.length > 0 ? widths : undefined,
  }
}

/**
 * Configuration after a column of values takes a width, or gives it back. Named by its values, the
 * column keeps it while the table does not show it.
 *
 * @param config Configuration.
 * @param target Values of the node of the column, and its measure (0 without measures).
 * @param width Width, in steps of the spacing scale; `null` for the default width.
 */
export function withColumnWidth(
  config: PivotConfig,
  target: PivotValueTarget,
  width: number | null,
): PivotConfig {
  const others = (config.column_widths ?? []).filter((column) => !sameTarget(column, target))
  const widths =
    width === null ? others : [...others, { path: target.path, measure: target.measure, width }]
  return { ...config, column_widths: widths.length > 0 ? widths : undefined }
}

/**
 * Configuration after the labels of the lines take a width, or give it back: that of their single
 * column, or that of the column of a level, which the level keeps wherever it goes.
 *
 * @param config Configuration.
 * @param level Level of the rows whose column it is; `null` for the labels in a single column.
 * @param width Width, in steps of the spacing scale; `null` for the default width.
 */
export function withLabelWidth(
  config: PivotConfig,
  level: number | null,
  width: number | null,
): PivotConfig {
  if (level === null) {
    return { ...config, labels_width: width ?? undefined }
  }
  return {
    ...config,
    rows: config.rows.map((row, index) =>
      index === level ? { ...row, width: width ?? undefined } : row,
    ),
  }
}

/**
 * Width of a section of the panel, in CSS pixels; `null` for its default width. A width saved in
 * steps of the spacing scale, before the widths in pixels, is read in pixels.
 *
 * @param config Configuration.
 * @param section Section.
 * @param step
 *     Step of the spacing scale (`--spacing`), in pixels, measured on the page.
 */
export function sectionWidth(
  config: PivotConfig,
  section: PivotSection,
  step: number,
): number | null {
  const fields = SECTION_WIDTH[section]
  const steps = config[fields.steps]
  return config[fields.px] ?? (steps === undefined ? null : steps * step)
}

/**
 * Configuration after a section of the panel takes a width, or gives it back; the width saved in
 * steps, if any, goes.
 *
 * @param config Configuration.
 * @param section Section.
 * @param width Width, in CSS pixels; `null` for the default width.
 */
export function withSectionWidth(
  config: PivotConfig,
  section: PivotSection,
  width: number | null,
): PivotConfig {
  const fields = SECTION_WIDTH[section]
  return { ...config, [fields.px]: width ?? undefined, [fields.steps]: undefined }
}
