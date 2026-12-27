/**
 * Abscisse: charts drawn in SVG from plain JSON. The core, without a framework: it can be imported
 * on a server, where nothing is drawn but where the figures can be computed.
 */

export type {
  Chart,
  ChartEvents,
  ChartInput,
  ChartState,
  DrawnSeries,
  Picked,
  TextPlace,
  ValueFormat,
} from './contracts/chart'
export type * from './contracts/data'
export type * from './contracts/options'
export type * from './contracts/spec'
export { checkChart, type ChartProblem } from './chart/checkChart'
export { createChart } from './chart/createChart'
export { dataSource } from './data/dataSource'
export { tableFromRows } from './data/rows'
export { ChartError, type ChartMessage, describeInEnglish, type MessageCode } from './messages'
export { DEFAULT_COLORS } from './settings/colors'
export { mergeOptions, completeOptions } from './settings/schema'
export type { CompleteOptions } from './settings/schema'
