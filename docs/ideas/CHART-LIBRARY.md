# Abscisse, the charting library

This document gathers the ideas for the charting library of Prisme: its name, its stack, its contracts and its rendering. The kinds, the computations and the reasons to write one are in `docs/ideas/CHARTS.md`. Nothing is implemented. Settled points are marked **[decided]**, the others are proposals.

## 1. Aims

- A library that knows nothing of Prisme, nor of the Pivoteur, and can be published on its own **[decided]**.
- The figures come from a provider that the application gives; the Pivoteur is one among others **[decided]**.
- A rendering with many settings **[decided]**, each with a default that suits most charts.
- Special care for the tooltips, the room of the labels of the axes and the labels of the values **[decided]**.
- Lines and bars first, stacked ones included, once the name, the stack and the contracts are settled **[decided]**.

## 2. Name

**Abscisse** **[decided]**: the coordinate that places a point along the X axis, the first thing one reads on a chart. The word is French, close to its form in English (abscissa), Spanish (abscisa), Italian (ascissa) and German (Abszisse), says what the library is about without being tied to Prisme, and was free on npm on 2026-12-25.

## 3. Stack

| Choice | Reason |
|---|---|
| Core written in strict TypeScript, delivered in JavaScript, without a framework | usable from any page with a `<script type="module">`; the types serve those who want them |
| `d3-scale`, `d3-shape`, `d3-array`, then `d3-sankey` | the hard computations; ISC and BSD-3-Clause |
| SVG | follows the CSS variables of the theme, sharp in print (`docs/ideas/CHARTS.md`, section 5) |
| A Vue component as a separate entry, `abscisse/vue` | Prisme uses it; Vue is not a dependency of the core |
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
  kind: 'lines' | 'bars' | 'ranks' | 'flows'
  x: Dimension
  y: Measure[]
  series?: Dimension
  stack?: 'values' | 'shares'
  /** Bars only. */
  direction?: 'vertical' | 'horizontal'
  /** Order of X: that of the provider, or the greatest value first. */
  sort?: 'given' | 'value'
}
/** A column that groups the rows. */
export interface Dimension { field: string; step?: string }
/** A figure per group. Without `compute`, the column is drawn as it is. */
export interface Measure { field: string; compute?: string; label?: string }

/** How to draw it. Plain JSON too, every key optional. */
export interface ChartOptions {
  /** Follows its container, or keeps one size. */
  size?: 'container' | { width: number; height: number }
  /** Without it: no tooltip, no guide, no keyboard, no click. */
  interactive?: boolean
  colors?: string[]
  line?: { width?: number; curve?: 'straight' | 'smooth' | 'step'; points?: 'none' | 'all' }
  bar?: { maxWidth?: number; radius?: number }
  /** `top`: ranks shown, 0 for all. `bend`: 0 straight, 1 turning from one disc to the next. */
  ranks?: { top?: number; bend?: number; names?: 'both' | 'end' }
  /** `gap`: between the flows of a node. `bend`: 0 straight, 1 a tight elbow halfway. */
  flows?: { gap?: number; bend?: number; nodeGap?: number; nodeWidth?: number; opacity?: number }
  /** Area under each line; on by default when the lines are stacked. */
  area?: boolean
  axes?: { x?: AxisOptions; y?: AxisOptions }
  tooltip?: {
    trigger?: 'group' | 'mark' | 'none'
    values?: 'all' | 'pointed'
    order?: 'series' | 'value'
    tone?: 'dark' | 'surface'
    opacity?: number
    swatch?: boolean
    total?: boolean
    shares?: boolean
  }
  guides?: { x?: Guide; y?: Guide }
  references?: { axis: 'x' | 'y'; at: number | string; label?: string }[]
  valueLabels?: { show?: 'none' | 'all' | 'last' | 'extremes'; overlap?: 'hide' | 'keep' }
  absent?: 'cut' | 'zero' | 'join' | 'dashed'
  legend?: { place?: 'top' | 'right' | 'bottom' | 'none' }
}
/** Line that follows the pointer. */
export interface Guide { line?: 'none' | 'solid' | 'dashed' | 'band'; label?: boolean }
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

Stacked lines in %, in plain JavaScript, from rows already computed:

```html
<div id="sales" style="height: 320px"></div>

<script type="module">
import { createChart, rowsProvider } from './abscisse.js'

const rows = [
  { month: '2026-01', country: 'France', amount: 4155 },
  { month: '2026-01', country: 'Belgique', amount: 2914 },
  { month: '2026-02', country: 'France', amount: 5073 },
  // …
]

createChart(document.getElementById('sales'), {
  spec: {
    kind: 'lines',
    x: { field: 'month' },
    y: [{ field: 'amount' }],
    series: { field: 'country' },
    stack: 'shares',
  },
  provider: rowsProvider(rows),
  options: { tooltip: { total: true, shares: true } },
})
</script>
```

The same chart in Vue:

```vue
<Abscisse :spec :provider :options class="h-80" @pick="filterOn" />
```

The same from the raw rows: `x` and `y` say what to compute, and the provider changes.

```ts
const spec = {
  kind: 'lines',
  x: { field: 'sold_at', step: 'month' },
  y: [{ field: 'amount', compute: 'sum' }],
  series: { field: 'country' },
  stack: 'shares',
}
// In Prisme: the Pivoteur computes.
createChart(element, { spec, provider: pivotProvider(result) })
// Elsewhere: a server receives the query and answers a table.
createChart(element, {
  spec,
  provider: {
    capabilities: { computes: ['sum'], steps: ['month'] },
    read: async (query, signal) =>
      (await fetch('/sales', { method: 'POST', body: JSON.stringify(query), signal })).json(),
  },
})
```

The query sent and an answer, for this chart:

```json
{ "groups": [{ "field": "sold_at", "step": "month" }, { "field": "country" }],
  "measures": [{ "field": "amount", "compute": "sum" }] }

{ "columns": [
    { "name": "sold_at", "type": "date", "values": ["2026-01", "2026-01", "2026-02"] },
    { "name": "country", "type": "text", "values": ["France", "Belgique", "France"] },
    { "name": "amount", "type": "number", "values": [4155, 2914, 5073] } ] }
```

## 5. Rendering

An interactive mock-up draws the kinds below and shows the code of each setting: [second section of the board](https://claude.ai/artifact/121D8ErMvPZnMYL2VAoRKY#abscisse), private to the maintainer. It is a prototype in plain JavaScript that follows section 4; run again as shown, its code gives the same drawing (2026-12-25).

### Exact shapes

A rounded shape blurs where a value ends **[decided]**. Bars have corners of 1 pixel, which can be set to 0; lines go straight from one value to the next. A smoothed line stays an option, off by default, as it shows values that do not exist between the points. The shares of a tooltip carry one decimal, so that they add up to 100% to a tenth or so.

### Static or responsive

Two settings, set apart: `size` follows the container, or keeps a width and a height; `interactive` at `false` gives a plain drawing, without tooltip, guide, keyboard nor click, for a report or an export. `toSvg` gives the same as a text.

### Tooltip and guides

- Tooltip, optional **[decided]**: `trigger` (the position on X, the mark alone, nothing), `values` (every series at that X, or the one pointed), `order`, `total`, `shares`, `swatch` (color of the series), `tone` (dark as the tooltips of Prisme, by default, or that of the page), `opacity` (75% by default **[decided]**).
- Guides that follow the pointer: on X a line, dashed or not, or a band; on Y a line. Each can carry its value on the axis (`label`).
- Defaults **[decided]**: a vertical line on lines, a band on bars.
- **References**, another thing: fixed lines at a value or a date, with a label (target, threshold).
- The tooltip never leaves the window and never lies under the pointer. The arrows of the keyboard move it from one X to the next.

### Room of the labels

The labels of an axis are measured, and the drawing takes the room left. When they do not fit, `labels.overflow` chooses: one in two and so on (default for dates and numbers), turned, on several lines, or cut with the whole text in the tooltip (default for categories). `maxSize` bounds the room they take.

### Labels of the values

None by default; all, the last of each line, or the lowest, set under its point, and the highest. A label that would cover another is left out. In a bar too short, it goes outside. Its color is that of the text, light or dark after its background.

### Points without a value

`absent` chooses, for lines and areas **[decided]**: line cut, down to 0, joined to the next point, or joined by a dashed line.

### Rankings

Two charts answer two questions **[decided]**; both are in the mock-up.

- **Who is first**: horizontal bars, the greatest first (`kind: 'bars', direction: 'horizontal', sort: 'value'`). Long labels have the room they need.
- **Who overtakes whom**: one line per series, its rank at each period, 1 at the top (`kind: 'ranks'`), known as a bump chart. The library ranks the values it receives, equal values at the same rank; the tooltip recalls the value beside the rank, as a rank hides the gap between two series.

The drawing of the second follows [this ranking of languages](https://www.developpez.net/forums/attachments/p625907d1/a/a/a) **[decided]**: the periods at the top, the rank in a disc, the names at both ends, a line flat near each disc. With `ranks.top`, a series that leaves the first ranks ends in a short line, and one that comes back is joined by a dotted line passing below. The turn between two discs is a drawing, as is a straight line: no rank exists between two periods.

A slope chart, which joins two dates by a straight line per series, is the kind `lines` with two values on X; it keeps the gaps that ranks hide.

### Sankey

`kind: 'flows'` reads the source in `x`, the target in `series` and the value in `y`. Two settings asked for: the gap between the flows of a node (`flows.gap`) and their elbow (`flows.bend`). No library of the board has both, read in their packages on 2026-12-25:

| Library | Gap between flows | Elbow |
|---|---|---|
| [ECharts](https://echarts.apache.org/en/option.html#series-sankey.lineStyle.curveness) 6.1.0 | no; between nodes, `nodeGap` | `lineStyle.curveness` |
| ApexSankey 1.16.2 (paid) | `edgeGap` | no |
| Unovis, G2, Carbon Charts, Plotly, Chart.js | no; between nodes | no |

The thickness of a flow always follows its value. The gap lengthens the node, whose height then stands for its value plus the gaps: 0 by default, so that heights stay exact.

## 6. Open questions

None: the plan of the work comes next.
The elbow asked for is that of [this notebook](https://observablehq.com/@eesur/where-does-ai-take-a-banks-workforce) **[decided]**, over `d3-sankey` with a drawing of its own: the flow goes straight, turns in the middle, then goes straight again. Drawn as one thick stroke along its middle line, it keeps its thickness in the turn; two edges drawn apart come closer there, and choke it. `flows.bend` is the share of the way taken by the turn. A turn too tight for a thick flow is widened as far as the room allows, or its inner edge would fold.

Two more traits come from it: the widest flows are drawn first, so that the thin ones pass over them, and each has a thin edge in the color of the background (`flows.outline`), so that a crossing reads as one over the other. At 0, the flows show through each other.

