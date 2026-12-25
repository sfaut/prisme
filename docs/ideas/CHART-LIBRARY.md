# Charting library

This document gathers the ideas for the charting library of Prisme: its name, its stack, its contracts and its rendering. The kinds, the computations and the reasons to write one are in `docs/ideas/CHARTS.md`. Nothing is implemented. Settled points are marked **[decided]**, the others are proposals.

## 1. Aims

- A library that knows nothing of Prisme, nor of the Pivoteur, and can be published on its own **[decided]**.
- The figures come from a provider that the application gives; the Pivoteur is one among others **[decided]**.
- A rendering with many settings **[decided]**, each with a default that suits most charts.
- Special care for the tooltips, the room of the labels of the axes and the labels of the values **[decided]**.
- Lines and bars first, stacked ones included, once the name, the stack and the contracts are settled **[decided]**.

## 2. Name

Free on npm on 2026-12-25: `dioptre`, `abscisse`, `aplat`. Proposal: **Dioptre**, the surface between two media where light changes direction: here, between the data and the drawing. It keeps to the optics of Prisme without its name. `trame` is set aside: free on npm, but [a known visualization tool](https://github.com/Kitware/trame) bears it.

## 3. Stack

| Choice | Reason |
|---|---|
| TypeScript, strict, no framework in the core | usable from any page |
| `d3-scale`, `d3-shape`, `d3-array`, then `d3-sankey` | the hard computations; ISC and BSD-3-Clause |
| SVG | follows the CSS variables of the theme, sharp in print (`docs/ideas/CHARTS.md`, section 5) |
| A Vue component as a separate entry, `dioptre/vue` | Prisme uses it; Vue is not a dependency of the core |
| Vite and Vitest | those of Prisme |
| MIT | that of Prisme |

It starts as a package of its own in this repository, with its own `package.json`, tests and examples. A rule of ESLint refuses an import from Prisme in it, so that moving it to its own repository stays a copy.

The work goes through four steps, each tested apart:

1. **Query**: the settings of the chart become a question to the provider.
2. **Table**: the provider answers with columns.
3. **Layout**: a pure function turns the table, the options and a size into a list of shapes, labels placed. No browser needed, hence tests on exact positions.
4. **Drawing**: the shapes become SVG, in the page or as a text (export, print at the width of the paper).

## 4. Contracts

Checked by the TypeScript compiler on 2026-12-25, with the three uses below.

### What is drawn, and how

The first two are plain JSON, which an application can save. A function, such as the format of the numbers, is given apart.

```ts
/** What to draw. Plain JSON: it is what an application saves. */
export interface ChartSpec {
  kind: 'lines' | 'bars'
  x: Dimension
  y: Measure[]
  series?: Dimension
  stack?: 'values' | 'shares'
}
/** A column that groups the rows. */
export interface Dimension { field: string; step?: string }
/** A figure per group. Without `compute`, the column is drawn as it is. */
export interface Measure { field: string; compute?: string; label?: string }

/** How to draw it. Plain JSON too, every key optional. */
export interface ChartOptions {
  axes?: { x?: AxisOptions; y?: AxisOptions }
  tooltip?: { trigger?: 'group' | 'mark' | 'none'; order?: 'series' | 'value'; total?: boolean }
  guides?: { x?: Guide; y?: Guide }
  references?: { axis: 'x' | 'y'; at: number | string; label?: string }[]
  valueLabels?: { show?: 'none' | 'all' | 'last' | 'extremes'; place?: 'auto' | 'inside' | 'outside'; overlap?: 'hide' | 'keep' }
  absent?: 'cut' | 'zero' | 'join' | 'dashed'
  legend?: { place?: 'top' | 'right' | 'bottom' | 'none' }
}
/** Line that follows the pointer. */
export interface Guide { line?: 'none' | 'solid' | 'dashed'; band?: boolean; snap?: boolean; label?: boolean }
export interface AxisOptions {
  title?: string; min?: number; max?: number; scale?: 'linear' | 'log'; grid?: boolean
  labels?: { overflow?: 'thin' | 'rotate' | 'wrap' | 'truncate'; maxSize?: number }
}
```

### The provider

```ts
/** Where the figures come from. The library asks, the provider computes. */
export interface DataProvider {
  capabilities: { computes: string[]; steps: string[] }
  read(query: DataQuery, signal: AbortSignal): Promise<ChartTable>
}
export interface DataQuery { groups: Dimension[]; measures: Measure[] }
/** The answer: columns of the same length, one row per group. */
export interface ChartTable {
  columns: { name: string; type: 'number' | 'date' | 'text'; values: (number | string | null)[] }[]
  /** Rows added for a period without data. */
  absent?: number[]
  /** What the drawing must tell: rows left out, result cut. */
  notes?: { code: string; count: number }[]
}
```

- The library never computes an aggregate: it asks. A `compute` the provider does not announce is an error that names it, never another figure in its place.
- `capabilities` lets the application offer only what its provider can do.
- `absent` tells the periods that the provider added. The drawing knows that they are empty, whatever value a table shows for them.
- `signal` stops a computation whose answer is no longer awaited.

Providers delivered with the library: rows already computed, given as an array. That of the Pivoteur stays in Prisme.

### Use

```ts
export interface Chart {
  update(change: Partial<ChartInput>): void
  toSvg(size: { width: number; height: number }): string
  on(event: 'pick', listener: (picked: { series?: string; x: string | number }) => void): () => void
  destroy(): void
}
export interface ChartInput { spec: ChartSpec; provider: DataProvider; options?: ChartOptions; format?: (value: number | string, field: string) => string }
export declare function createChart(element: HTMLElement, input: ChartInput): Chart
export declare function rowsProvider(rows: Record<string, number | string | null>[]): DataProvider
```

Three providers for the same call:

```ts
// Rows already computed, without Prisme.
createChart(element, { spec, provider: rowsProvider(rows) })
// Raw rows, computed by the Pivoteur.
createChart(element, { spec, provider: pivotProvider(result) })
// Any server that answers a table.
createChart(element, { spec, provider: { capabilities, read: (query, signal) => fetchTable(query, signal) } })
```

## 5. Rendering

### Tooltip and guides

Read in the types of ECharts 6.1.0 and Carbon Charts 1.27.28:

| Feature | ECharts | Carbon Charts | Dioptre |
|---|---|---|---|
| Every series at the X pointed, or the mark alone | `trigger` | ruler, or the point | `tooltip.trigger` |
| Vertical line that follows the pointer | `axisPointer`: line, or band of the category | `ruler` | `guides.x`: line, dashed or not, or band |
| Horizontal line | on the axis Y as well, or both as a cross | no | `guides.y` |
| Line drawn to the nearest value | `snap` | always | `snap` |
| Value shown on the axis, at the end of the line | `axisPointer.label` | no | `label` |
| Total | to write | `showTotal` | `tooltip.total` |
| Order of the lines | `order` | no | `tooltip.order` |

Defaults: a vertical line on lines and areas, a band on bars; horizontal bars take the horizontal line in its place; a scatter plot takes both. A horizontal line that carries its value on the axis can be asked for anywhere, to compare a point with the others.

A **reference** is another thing: a fixed line, at a value or a date, with its label (target, threshold). It has its own setting, `references`.

The tooltip never leaves the window and never lies under the pointer. It takes the keyboard too: the arrows move from one X to the next.

### Room of the labels

The labels of an axis are measured, and the drawing takes the room left. When they do not fit, `labels.overflow` chooses: one in two and so on (default for dates and numbers), turned, on several lines, or cut with the whole text in the tooltip (default for categories). `maxSize` bounds the room they take.

### Labels of the values

None by default; all, the last of each line, or the lowest and the highest. A label that would cover another is left out. In a bar too short, it goes outside. Its color is that of the text, light or dark after its background.

### Points without a value

`absent` chooses, for lines and areas **[decided]**: line cut, down to 0, joined to the next point, or joined by a dashed line.

## 6. Open questions

1. The name.
2. The contracts of section 4: anything missing before lines and bars start?
