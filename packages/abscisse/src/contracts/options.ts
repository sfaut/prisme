/**
 * How a chart is drawn: plain JSON too. Every key is optional; the defaults, and what each key
 * accepts, are in `settings/schema.ts`.
 */

export interface ChartOptions {
  /**
   * Follows its container (default), or keeps one size.
   */
  size?: 'container' | Size

  /**
   * `false`: no tooltip, no guide, no keyboard, no click. Default: true.
   */
  interactive?: boolean

  /**
   * Colors of the series, in the order they are given: hexadecimal, or a variable of the page.
   */
  colors?: string[]

  /**
   * Color of some series by their name, in place of the one of their rank; for a pie, that of the
   * values of X, and for flows, that of the nodes. A name the data do not have changes nothing.
   */
  colorsByName?: Record<string, string>

  // Marks
  line?: LineOptions
  bar?: BarOptions
  histogram?: HistogramOptions
  pie?: PieOptions
  ranks?: RankOptions
  flows?: FlowOptions
  funnel?: FunnelOptions
  gauge?: GaugeOptions
  units?: UnitOptions
  heat?: HeatOptions

  /**
   * Area under each line. Default: 'auto', when the lines are stacked.
   */
  area?: boolean | 'auto'

  /**
   * Of the areas. Default: 0.25.
   */
  areaOpacity?: number

  /**
   * Drawing of the points without a value. Default: 'cut'. In a stack, the line is only cut where
   * no series has a value: a series without one adds nothing to the others.
   */
  absent?: 'cut' | 'zero' | 'join' | 'dashed'

  /**
   * First and last slices of dates: drawn over the time the data cover
   * (default), or as the others, with a warning in the chart.
   */
  edges?: 'extent' | 'full'

  /**
   * Number of categories beyond which a chart says that it is hard to read; 0, never. Dates do not
   * count: they are read as a whole. Default: 50.
   */
  legible?: number

  // Around the marks
  title?: HeadingOptions
  subtitle?: HeadingOptions
  axes?: { x?: AxisOptions; y?: AxisOptions }
  guides?: { x?: GuideOptions; y?: GuideOptions }
  references?: Reference[]
  valueLabels?: ValueLabelOptions
  legend?: LegendOptions
  tooltip?: TooltipOptions
}

/**
 * The title or the subtitle, above the chart and its legend.
 */
export interface HeadingOptions {
  /**
   * Nothing is written, and no room taken, without a text. Too long for a line, it goes on the
   * next ones.
   */
  text?: string

  /**
   * Default: 'left'.
   */
  align?: 'left' | 'center' | 'right'

  /**
   * Height of the letters, in pixels. Default: 16 for the title, 13 for the subtitle.
   */
  size?: number

  /**
   * Default: true for the title, false for the subtitle.
   */
  bold?: boolean

  /**
   * Hexadecimal, or a variable of the page. Default: '', that of the text for the title, that of
   * the axes for the subtitle.
   */
  color?: string
}

/**
 * A size, in pixels.
 */
export interface Size {
  width: number
  height: number
}

export interface LineOptions {
  /**
   * Default: 2.
   */
  width?: number

  /**
   * Default: 'straight'.
   */
  curve?: 'straight' | 'smooth' | 'step'

  /**
   * Default: 'none'.
   */
  points?: 'none' | 'all'
}

export interface BarOptions {
  /**
   * Default: 40.
   */
  maxWidth?: number

  /**
   * Corners, in pixels. Default: 1.
   */
  radius?: number
}

/**
 * Classes of a histogram whose `bins` does not say otherwise.
 */
export interface HistogramOptions {
  /**
   * Number of classes, at most. Default: 20.
   */
  classes?: number

  /**
   * Classes without a row. Default: 'zero'.
   */
  empty?: 'zero' | 'omit'
}

export interface PieOptions {
  /**
   * Share of the radius left empty; above 0, a donut. Default: 0.
   */
  hole?: number

  /**
   * In the hole: the total, the name of the figure, or both. Default: 'total'. In a slice zoomed
   * on, its name shows in place of that of the figure, and a click there goes back.
   */
  center?: 'none' | 'total' | 'title' | 'both'

  /**
   * Default: 'outside', joined to the slice by a line. With several levels, the outer ring alone
   * has labels outside, the others their names inside. A label without room is in the tooltip.
   */
  labels?: 'outside' | 'inside' | 'none'

  /**
   * Default: name and share.
   */
  content?: ('name' | 'value' | 'share')[]

  /**
   * Gathered as one slice: those under a share of their parent, and those
   * beyond a number. 0 turns a threshold off. Default: 0.02 and 8. One alone
   * under them keeps its name; past the number of colors, the smallest are
   * gathered whatever the thresholds.
   */
  others?: { share?: number; count?: number }

  /**
   * Rings shown. Default: 0, for all.
   */
  depth?: number
}

export interface RankOptions {
  /**
   * Ranks shown. Default: 0, for all.
   */
  top?: number

  /**
   * Share of the gap taken by the turn; 0 draws a straight line. Default: 0.5.
   */
  bend?: number

  /**
   * Names at both ends (default), or at the right end alone.
   */
  names?: 'both' | 'end'

  /**
   * Podium: gap with the first. Default: false.
   */
  gap?: boolean

  /**
   * Thickness of the lines, in pixels. Default: 3.
   */
  width?: number

  /**
   * Makes the other series lighter while one is read. Default: true.
   */
  fade?: boolean
}

export interface FunnelOptions {
  /**
   * Joins each step to the next one by a lighter shape. Default: true.
   */
  joined?: boolean

  /**
   * Shares written: of the first step, on the right; of the step before, between both. Default:
   * 'both'.
   */
  shares?: 'both' | 'first' | 'previous' | 'none'
}

/**
 * Gauge: one arc for a figure, or one ring per value of X, or per measure.
 */
export interface GaugeOptions {
  /**
   * Bounds of the dial. Default: 0, and the round number that follows the greatest figure, band and
   * target. A figure beyond them is drawn at the bound, and told.
   */
  min?: number
  max?: number | null

  /**
   * Part of the circle that the dial takes, in degrees, from 90 to 360. Default: 270.
   */
  sweep?: number

  /**
   * How the figure is shown: by the length of the arc (default), or by a needle, for one figure
   * alone.
   */
  shape?: 'arc' | 'needle'

  /**
   * Thickness of the ring, or of all the rings, as a share of the radius. Default: 0, for 0.26
   * with one ring and 0.7 with several.
   */
  width?: number

  /**
   * Rounded ends. Default: false.
   */
  round?: boolean

  /**
   * Values written along the dial, with their ticks. Default: false.
   */
  ticks?: boolean

  /**
   * Zones of the dial: the arc takes the color of the one that holds its figure.
   */
  bands?: GaugeBand[]

  /**
   * Values to reach, marked across the rings.
   */
  targets?: GaugeTarget[]

  /**
   * Figure written in the middle. Default: true.
   */
  value?: boolean
}

export interface GaugeBand {
  from: number
  to: number
  color: string
  label?: string
}

export interface GaugeTarget {
  at: number
  label?: string

  /**
   * Default: that of the texts.
   */
  color?: string
}

/**
 * Outlines that the library knows, each one as a mark and as an arrangement.
 */
export type OutlineName =
  | 'triangle'
  | 'diamond'
  | 'hexagon'
  | 'star'
  | 'heart'
  | 'drop'
  | 'house'
  | 'person'
  | 'tree'
  | 'bolt'

/**
 * An outline of one's own: the `d` of an SVG path, in a box of 100 by 100 unless `box` says
 * another one.
 */
export interface OwnOutline {
  path: string

  /**
   * Left, top, width and height, as the `viewBox` of an SVG.
   */
  box?: number[]
}

/**
 * An image as a mark: its address, or a file as a `data:` address.
 */
export interface OwnImage {
  image: string

  /**
   * Fills the image with the color of its part, its transparent areas left aside. Without it, the
   * image keeps its colors, which no longer tell the parts. Default: true.
   */
  tint?: boolean
}

/**
 * Units: one mark for one unit, or for a number of them. A waffle is the arrangement 'grid' with
 * the mark 'square'.
 */
export interface UnitOptions {
  /**
   * Default: 'circle'.
   */
  mark?: 'circle' | 'square' | OutlineName | OwnOutline | OwnImage

  /**
   * How the marks stand together: in rows, as seats around a circle or a half circle, in one group
   * or in one column per part, or inside an outline. Default: 'grid'.
   */
  layout?: 'grid' | 'circle' | 'half' | 'groups' | 'columns' | 'funnel' | OutlineName | OwnOutline

  /**
   * What the marks count: the values (default), or the shares of a whole.
   */
  count?: 'value' | 'share'

  /**
   * Value of one mark. Default: 0, for the round number that keeps `most` marks at most; it is
   * then written under the drawing.
   */
  each?: number

  /**
   * Default: 400.
   */
  most?: number

  /**
   * Marks of a drawing of shares. Default: 100.
   */
  total?: number

  /**
   * The whole that the parts are taken from, the rest being drawn in gray. Default: 0, for their
   * sum.
   */
  whole?: number

  /**
   * Marks of a row, in a grid and in each column of 'columns'. Default: 0, for as many as make the
   * greatest marks; 10 in a grid of shares.
   */
  columns?: number

  /**
   * Way the parts follow one another in a grid, in an outline and around a circle, where 'right'
   * gives each one a sector, 'down' the outer rows first, 'up' the inner ones first. Default:
   * 'auto', 'right' around a circle, 'down' elsewhere.
   */
  fill?: 'auto' | 'down' | 'up' | 'right'

  /**
   * Seats of 'circle' and 'half': the part of the circle that they take, in degrees, from 30 to
   * 360. Default: 0, for 360 and 180.
   */
  sweep?: number

  /**
   * Seats: radius of the hole in the middle, as a share of that of the whole. Default: null, for
   * 0.18 around a circle and 0.36 in a half circle.
   */
  hole?: number | null

  /**
   * Seats: number of rows, which then decides of the hole. Default: 0, as the marks need.
   */
  rows?: number

  /**
   * Turns the seats or an outline, clockwise, in degrees. Default: 0.
   */
  turn?: number

  /**
   * Funnel: width of its tube and height of its tube, as shares of its own. Default: 0.28 and 0.4.
   */
  neck?: number
  tube?: number

  /**
   * 'groups' and 'columns': parts side by side. Default: 0, for as many as make the greatest groups,
   * and for all the columns.
   */
  across?: number

  /**
   * 'groups' and 'columns': writes the name and the figure of each part under it. Default: true.
   */
  names?: boolean

  /**
   * Room between two marks, as a share of their distance. Default: 0.15.
   */
  gap?: number
}

/**
 * Heatmap: one cell per value of X and per series, its color telling its figure.
 */
export interface HeatOptions {
  /**
   * One row per series (default), or days as in a calendar: one column per week, one row per day
   * of the week, one block per year.
   */
  layout?: 'grid' | 'calendar'

  /**
   * Default: 'square'.
   */
  shape?: 'square' | 'circle' | 'diamond' | 'hexagon'

  /**
   * One color, from light to full, or two on both sides of `middle`. Default: 'auto', two when the
   * figures stand on both sides of it.
   */
  scale?: 'auto' | 'one' | 'two'
  middle?: number

  /**
   * Color above the middle, or the only one. Default: '', the first of the palette.
   */
  color?: string

  /**
   * Color under the middle. Default: '', the one of the palette farthest from the other.
   */
  under?: string

  /**
   * Number of colors on each side of the middle. Default: 0, as many as there are figures.
   */
  steps?: number

  /**
   * Bounds of the colors. Default: those of the figures. A figure beyond them takes the color of
   * the bound, and is told.
   */
  min?: number | null
  max?: number | null

  /**
   * Stretches the cells over the room, instead of keeping them as wide as high. Default: false.
   */
  stretch?: boolean

  /**
   * Between two cells, in pixels. Default: 2.
   */
  gap?: number

  /**
   * Corners of the squares, in pixels. Default: 2.
   */
  radius?: number
}

export interface FlowOptions {
  /**
   * Between the flows of a node, in pixels. Default: 0.
   */
  gap?: number

  /**
   * Share of the gap between two nodes taken by the turn. Default: 0.7.
   */
  bend?: number

  /**
   * Edge in the color of the background, seen where flows cross. Default: 1.
   */
  outline?: number

  /**
   * Default: 0.45.
   */
  opacity?: number

  /**
   * Between two nodes, in pixels. Default: 18.
   */
  nodeGap?: number

  /**
   * Default: 12.
   */
  nodeWidth?: number
}

export interface AxisOptions {
  title?: string

  /**
   * Axis of numbers: lowest and highest values shown. Default: `null`, read in the figures. What
   * lies beyond is cut, and told in the chart.
   */
  min?: number | null
  max?: number | null

  /**
   * Axis of the figures: starts at 0, whatever the figures. Default: false. Bars, areas and
   * stacks do, unless `min` or `max` says otherwise.
   */
  zero?: boolean

  /**
   * Axis of numbers. Default: 'linear'. A logarithmic axis has no place for 0 nor below: these
   * values are left out, and told in the chart. Bars start at its lowest value, the power of ten
   * under the smallest figure unless `min` says otherwise: their ends tell the figures, their
   * lengths no longer compare them. A stack has no logarithmic axis.
   */
  scale?: 'linear' | 'log'
  grid?: boolean
  labels?: AxisLabelOptions
}

export interface AxisLabelOptions {
  /**
   * What to do when the labels do not fit: one in two and so on, turned, on several lines, or cut.
   * Default: 'auto', one in two for dates and numbers, cut for texts as long as something of them
   * is left to read. Dates and numbers are only thinned or turned: cut, they would be others.
   */
  overflow?: 'auto' | 'thin' | 'rotate' | 'wrap' | 'truncate'

  /**
   * Longest label once turned, in pixels. Default: 90.
   */
  maxSize?: number
}

/**
 * Follows the pointer.
 */
export interface GuideOptions {
  /**
   * On X, default: 'auto', a line for lines, a band for bars. On Y, default: 'none'; a band is
   * drawn as a line.
   */
  line?: 'auto' | 'none' | 'solid' | 'dashed' | 'band'

  /**
   * Value shown on the axis. Default: false.
   */
  label?: boolean
}

/**
 * A fixed line: a target, a threshold, a date.
 */
export interface Reference {
  axis: 'x' | 'y'
  at: number | string
  label?: string

  /**
   * Default: that of the text.
   */
  color?: string
}

export interface ValueLabelOptions {
  /**
   * Default: 'none'.
   */
  show?: 'none' | 'all' | 'last' | 'extremes'

  /**
   * A label that would cover another is hidden (default), or kept.
   */
  overlap?: 'hide' | 'keep'
}

export interface LegendOptions {
  /**
   * Default: 'top'.
   */
  place?: 'top' | 'right' | 'bottom' | 'none'

  /**
   * Shown for a single series too. Default: false.
   */
  single?: boolean
}

export interface TooltipOptions {
  /**
   * What opens it: the pointer anywhere over the figures, which reads the nearest value of X
   * (default), a mark alone, or nothing.
   */
  trigger?: 'group' | 'mark' | 'none'

  /**
   * Where it stands: near the pointer, which it follows (default), beside the mark read, or over
   * it.
   */
  place?: 'pointer' | 'beside' | 'over'

  /**
   * Every series at that X (default), or the one pointed.
   */
  values?: 'all' | 'pointed'

  /**
   * Order of the series (default), or the greatest value first.
   */
  order?: 'series' | 'value'

  /**
   * Dark (default), or that of the page.
   */
  tone?: 'dark' | 'surface'

  /**
   * Default: 0.85.
   */
  opacity?: number

  /**
   * Color of the series. Default: true.
   */
  swatch?: boolean

  /**
   * Default: false.
   */
  total?: boolean

  /**
   * Share of the total, in %. Default: false. A pie always tells it.
   */
  shares?: boolean
}
