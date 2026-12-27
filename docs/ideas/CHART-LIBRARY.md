# Abscisse, the charting library

This document gathers the ideas for the charting library of Prisme: its name, its stack, its contracts and its rendering. The reasons to write one are in `docs/ideas/CHARTS.md`, the computations of the Pivoteur in `docs/roadmaps/PIVOTER.md`, section 7. Its base is written in `packages/abscisse/` since 2026-12-27, whose `src/contracts/` prevails over the types below: the work, its decisions and its steps are in `docs/roadmaps/ABSCISSE.md`, which prevails over this document. Settled points are marked **[decided]**, the others are proposals.

## 1. Aims

- A library that knows nothing of Prisme, nor of the Pivoteur, and can be published on its own **[decided]**.
- The figures come from a provider that the application gives; the Pivoteur is one among others **[decided]**.
- A rendering with many settings **[decided]**, each with a default that suits most charts.
- Special care for the tooltips, the room of the labels of the axes and the labels of the values **[decided]**.
- Six kinds in the first version **[decided]**: lines, bars, pie and donut, histogram, Sankey, ranking.

## 2. Name

**Abscisse** **[decided]**: the coordinate that places a point along the X axis, the first thing one reads on a chart. The word is French, close to its form in English (abscissa), Spanish (abscisa), Italian (ascissa) and German (Abszisse), says what the library is about without being tied to Prisme, and was free on npm on 2026-12-25.

## 3. Stack

| Choice | Reason |
|---|---|
| Core written in strict TypeScript, delivered in JavaScript, without a framework | usable from any page with a `<script type="module">`; the types serve those who want them |
| `d3-scale`, `d3-shape`, `d3-array`, `d3-sankey`, `d3-hierarchy` | the hard computations; ISC and BSD-3-Clause |
| SVG | follows the CSS variables of the theme, sharp in print (`docs/ideas/CHARTS.md`, section 2) |
| A Vue component as a separate entry, `abscisse/vue` | Prisme uses it; Vue is not a dependency of the core |
| Palettes and measures of colors as an entry of their own, `abscisse/palette` | A chart receives its colors, and knows no palette: an application takes this part only if it offers a choice |
| An HTML element as another entry, `abscisse/element` | `<abscisse-chart>` serves a plain page, htmx and the frameworks without a wrapper |
| Vite and Vitest | those of Prisme |
| MIT | that of Prisme |

### Package, then repository

It starts as a package of its own in this repository, then moves to its own repository once its API is stable **[decided]**.

```
packages/abscisse/    its package.json, sources, tests, examples and README
web/                  uses it through an alias to its sources
```

- `abscisse` is an alias of `web/vite.config.ts` and `web/tsconfig.app.json` to `packages/abscisse/src/index.ts`: a change of the library shows at once, without a build. A dependency `file:../packages/abscisse` would link the built files, to be built again at each change.
- Prisme writes `import { createChart } from 'abscisse'`, as it will once the library is on npm.
- The API and its use change in one commit while the needs of Prisme shape it; two repositories would ask for a version, or a link, at each trial.
- A rule of ESLint refuses an import from Prisme in the package, and its tests run without Prisme.
- [`git subtree split`](https://github.com/git/git/blob/master/contrib/subtree/git-subtree.adoc) takes the folder out with its history; in Prisme, the line of the dependency alone changes.
- The name is only kept by a first publication on npm.

### Steps

The work goes through four main steps, each tested apart:

1. **Query**: the settings of the chart become a question to the provider.
2. **Table**: the provider answers with columns.
3. **Layout**: a pure function turns the table, the options and a size into a list of shapes, labels placed. No browser needed, hence tests on exact positions.
4. **Drawing**: the shapes become SVG, in the page or as a text (export, print at the width of the paper).

## 4. Contracts

A chart is made of three things: **what** to draw (`spec`), **where** the figures come from (`provider`), **how** to draw it (`options`). The examples come first, the types after them.

### A first chart

Stacked lines in %, in plain JavaScript, from rows already computed:

```html
<div id="sales" style="height: 320px"></div>

<script type="module">
  import { createChart, dataProvider } from './abscisse.js'

  const rows = [
    { month: '2026-01', country: 'France', amount: 4155 },
    { month: '2026-01', country: 'Belgique', amount: 2914 },
    { month: '2026-02', country: 'France', amount: 5073 },
    // …
  ]

  const spec = {
    kind: 'lines',
    x: { field: 'month' },
    y: [{ field: 'amount' }],
    series: { field: 'country' },
    stack: 'shares',
  }

  const options = {
    tooltip: { total: true, shares: true },
  }

  createChart(document.getElementById('sales'), {
    spec,
    options,
    provider: dataProvider(rows),
  })
</script>
```

### In Vue

```vue
<Abscisse
  :spec
  :provider
  :options
  class="h-80"
  @pick="filterOn"
/>
```

### The data: which provider

One rule: the figures always come through a provider. Which one depends on the data at hand; someone without Prisme gives rows or columns, as they prefer **[decided]**.

| Data | Provider | Computes |
|---|---|---|
| Rows or columns, raw or already computed | `dataProvider(data)` | when `compute` asks: sum, average, count, lowest, highest, grouped by any column |
| A server | an object with a `read` of one's own | the server |
| A result of Prisme | `pivotProvider(result)`, in Prisme alone | the Pivoteur |

`dataProvider` is delivered with the library from its first version, with its tests **[decided]**.

**Computed or not**: `compute`, in the `spec`, is what tells it **[decided]**.

| `y` | What the provider does |
|---|---|
| `[{ field: 'amount' }]` | draws the values as they are, one per point; several for one point are an error |
| `[{ field: 'amount', compute: 'sum' }]` | groups the rows by `x` and `series`, and adds the amounts up |

Two providers, one for each line of this table, were tried in the mock-up: the choice said a second time what `compute` says already, with an error when the two disagreed. `pivotProvider` works the same way, with the aggregate "None" of the Pivoteur for the first line.

**Rows or columns**: the provider takes the two forms, and tells them apart by the container, without a look at the values **[decided]**.

| Data | Form |
|---|---|
| A list: `[{ month: '2026-01', amount: 7069 }]` | rows |
| An object: `{ month: ['2026-01'], amount: [7069] }` | columns |

A value of JavaScript is a list or is not (`Array.isArray`), so nothing is guessed, even with one row or one column. TypeScript makes the same distinction when the code is written. An empty list, or columns without values, give an empty chart, without an error.

The first five cases show each source of data, then come those that need care.

### Case 1: rows

The usual form in JavaScript, and that of most servers: one object per row. Here the amounts are already computed: `y` has no `compute`.

```js
const rows = [
  { month: '2026-01', country: 'France', amount: 4155 },
  { month: '2026-01', country: 'Belgique', amount: 2914 },
  { month: '2026-02', country: 'France', amount: 5073 },
  { month: '2026-02', country: 'Belgique', amount: 1717 },
]

const spec = {
  kind: 'lines',
  x: { field: 'month', type: 'date' },
  y: [{ field: 'amount' }],
  series: { field: 'country' },
}

createChart(element, {
  spec,
  provider: dataProvider(rows),
})
```

JSON has no dates, so a text is a date only when `type` says so.

### Case 2: columns

The same chart, from one list of values per column. The `spec` does not change.

```js
const columns = {
  month: ['2026-01', '2026-01', '2026-02', '2026-02'],
  country: ['France', 'Belgique', 'France', 'Belgique'],
  amount: [4155, 2914, 5073, 1717],
}

createChart(element, {
  spec,
  provider: dataProvider(columns),
})
```

### Case 3: raw data

One row per sale: several a month in each country, several a day at times. Nothing is computed yet.

```js
const sales = [
  // January, France
  { sold_at: '2026-01-04', country: 'France', shelf: 'Livres', amount: 40 },
  { sold_at: '2026-01-04', country: 'France', shelf: 'Jeux', amount: 25 },
  { sold_at: '2026-01-19', country: 'France', shelf: 'Livres', amount: 60 },
  { sold_at: '2026-01-27', country: 'France', shelf: 'Jeux', amount: 35 },

  // January, Belgique
  { sold_at: '2026-01-04', country: 'Belgique', shelf: 'Livres', amount: 30 },
  { sold_at: '2026-01-22', country: 'Belgique', shelf: 'Livres', amount: 55 },
  { sold_at: '2026-01-22', country: 'Belgique', shelf: 'Jeux', amount: 20 },

  // February, France
  { sold_at: '2026-02-03', country: 'France', shelf: 'Livres', amount: 30 },
  { sold_at: '2026-02-03', country: 'France', shelf: 'Livres', amount: 45 },
  { sold_at: '2026-02-15', country: 'France', shelf: 'Jeux', amount: 70 },

  // February, Belgique
  { sold_at: '2026-02-11', country: 'Belgique', shelf: 'Jeux', amount: 15 },
  { sold_at: '2026-02-11', country: 'Belgique', shelf: 'Livres', amount: 50 },
  { sold_at: '2026-02-24', country: 'Belgique', shelf: 'Jeux', amount: 25 },
]
```

`compute` and `step` say what to do with them: here, add the amounts up by month and by country.

```js
const spec = {
  kind: 'lines',
  x: { field: 'sold_at', step: 'month' },
  y: [{ field: 'amount', compute: 'sum' }],
  series: { field: 'country' },
}

createChart(element, {
  spec,
  provider: dataProvider(sales),
})
```

The 13 sales become 4 points:

| Month | Country | Sales added | Total |
|---|---|---|---|
| 2026-01 | France | 40 + 25 + 60 + 35 | 160 |
| 2026-01 | Belgique | 30 + 55 + 20 | 105 |
| 2026-02 | France | 30 + 45 + 70 | 145 |
| 2026-02 | Belgique | 15 + 50 + 25 | 90 |

**Any column groups**, whatever it holds. The same sales by shelf and by country, without any date:

```js
const spec = {
  kind: 'bars',
  x: { field: 'shelf' },
  y: [{ field: 'amount', compute: 'sum' }],
  series: { field: 'country' },
}
```

| Shelf | Country | Total |
|---|---|---|
| Livres | France | 175 |
| Livres | Belgique | 135 |
| Jeux | France | 130 |
| Jeux | Belgique | 60 |

`step` is an option of the dates alone **[decided]**: a period, from the century to the microsecond, or a free slice such as `{ every: 10, unit: 'minute' }`. `part` takes its place to group by a part of the date, all years together: every March in one point. Without it, a date groups by its exact value. The groups are named in a neutral form, after the start of the slice (`20XX`, `202X`, `2026`, `2026-H1`, `2026-Q1`, `2026-01`, `2026-W05`, `2026-01-04`, `2026-01-04T10:20`), which `format` writes in the language of the reader; `pivotProvider` turns the labels of the Pivoteur (`2026-T1`, `2026-S05`) into it.

The same sales in columns:

```js
const salesColumns = {
  sold_at: [
    '2026-01-04', '2026-01-04', '2026-01-19', '2026-01-27', '2026-01-04',
    '2026-01-22', '2026-01-22', '2026-02-03', '2026-02-03', '2026-02-15',
    '2026-02-11', '2026-02-11', '2026-02-24',
  ],
  country: [
    'France', 'France', 'France', 'France', 'Belgique', 'Belgique',
    'Belgique', 'France', 'France', 'France', 'Belgique', 'Belgique',
    'Belgique',
  ],
  amount: [
    40, 25, 60, 35, 30, 55, 20, 30, 45, 70, 15, 50, 25,
  ],
}

createChart(element, {
  spec,
  provider: dataProvider(salesColumns),
})
```

### Case 4: a server

The provider sends the query and gives back a table. The query, for the first chart of case 3:

```json
{
  "groups": [
    { "field": "sold_at", "step": "month" },
    { "field": "country" }
  ],
  "measures": [
    { "field": "amount", "compute": "sum" }
  ]
}
```

A server that answers in rows goes through `tableFromRows`:

```js
const salesServer = {
  capabilities: {
    computes: ['sum'],
    steps: ['month'],
  },

  async read(query, signal) {
    const response = await fetch('/sales', {
      method: 'POST',
      body: JSON.stringify(query),
      signal,
    })
    const rows = await response.json()

    return tableFromRows(rows, query)
  },
}
```

A server that answers in columns sends the table itself, and `read` ends with `return response.json()`:

```json
{
  "columns": [
    {
      "name": "sold_at",
      "type": "date",
      "values": ["2026-01", "2026-01", "2026-02", "2026-02"]
    },
    {
      "name": "country",
      "type": "text",
      "values": ["France", "Belgique", "France", "Belgique"]
    },
    {
      "name": "sum(amount)",
      "type": "number",
      "values": [160, 105, 145, 90]
    }
  ]
}
```

### Case 5: Prisme

A result of a query, raw or already grouped by the SQL. The Pivoteur computes, and Prisme hands over columns, the form of its own store.

```js
createChart(element, {
  spec,
  provider: pivotProvider(result),
})
```

`pivotProvider` computes nothing itself: it turns the query into a request to the engine of the Pivoteur (`crates/pivot`), then its answer into columns. Prisme uses no other provider: the engine adds decimals exactly, `dataProvider` as JavaScript does (0.1 + 0.2 gives 0.30000000000000004), and a chart must give the figures of the table beside it. A test gives the same data to both and compares them, within that difference.

### The table, in all cases

Every provider ends with the same table, in columns **[decided]**. That of the first chart of case 3 is the JSON above.

- **Order**: first the groups, `x` then `series`, then the measures, in the order of the query. The library reads the columns by their place; the name is only shown. The sum and the average of one column can thus come together.
- **Rows**: one per point. Their order is that of the chart, unless `sort` says otherwise.
- **No value**: `null`.
- **Why columns**: they carry their type and allow two of the same name. Their speed, twice that of rows, is not felt at the size of a chart (`docs/reference/PERFORMANCES.md`, chapter 26).

Two measures of one column, from the sales of case 3:

```js
const spec = {
  kind: 'bars',
  x: { field: 'country' },
  y: [
    { field: 'amount', compute: 'sum', label: 'Total' },
    { field: 'amount', compute: 'avg', label: 'Average' },
  ],
}
```

```json
{
  "columns": [
    {
      "name": "country",
      "type": "text",
      "values": ["France", "Belgique"]
    },
    {
      "name": "Total",
      "type": "number",
      "values": [305, 195]
    },
    {
      "name": "Average",
      "type": "number",
      "values": [43.57142857142857, 32.5]
    }
  ]
}
```

### Case 6: a period without data

Nothing was sold in February. A provider that computes adds the month and tells it in `absent`, which counts the rows from 0. The drawing can then cut the line, or dash it, where a true total of 0 would be drawn as any other.

```js
const sales = [
  { sold_at: '2026-01-04', amount: 40 },
  { sold_at: '2026-03-09', amount: 55 },
]

const spec = {
  kind: 'lines',
  x: { field: 'sold_at', step: 'month' },
  y: [{ field: 'amount', compute: 'sum' }],
}

const options = { absent: 'dashed' }

createChart(element, {
  spec,
  options,
  provider: dataProvider(sales),
})
```

```json
{
  "columns": [
    {
      "name": "sold_at",
      "type": "date",
      "values": ["2026-01", "2026-02", "2026-03"]
    },
    {
      "name": "sum(amount)",
      "type": "number",
      "values": [40, 0, 55]
    }
  ],
  "absent": [1]
}
```

### Case 7: a Sankey

One row per flow: `x` is the source, `series` the target.

```js
const orders = [
  { from: 'Site', to: 'France', count: 2600 },
  { from: 'Site', to: 'Belgique', count: 1500 },
  { from: 'France', to: 'Livrée', count: 2400 },
  { from: 'France', to: 'Retournée', count: 200 },
]

const spec = {
  kind: 'flows',
  x: { field: 'from' },
  y: [{ field: 'count' }],
  series: { field: 'to' },
}

createChart(element, {
  spec,
  provider: dataProvider(orders),
})
```

### Case 8: something to tell

A provider that leaves rows out says so in `notes`, and the chart shows it, rather than dropping them in silence:

```json
{
  "columns": [],
  "notes": [
    { "code": "out-of-bounds", "count": 12 }
  ]
}
```

### Errors

Never a wrong chart in silence **[decided]**: the message takes the place of the chart.

| Situation | Message |
|---|---|
| Several rows for one point, without a computation | `2 values for "01, France": say what to compute, with compute: "sum" for example` |
| A period without a computation | `step "month" given without a computation: say what to compute, with compute: "sum" for example` |
| A computation for some measures only | `"margin" has no computation, another measure has one: give one to each, or to none` |
| Unknown computation | `"median" is unknown: this provider computes sum, avg, count, min, max` |
| Unknown column | `no column "amout": the rows have month, country, amount` |
| Columns of different lengths | `columns of different lengths: month 4, amount 3` |
| Rows without names of columns, `[['2026-01', 7069]]` | `row 0 is a list, without names of columns: give a list of rows, [{ month: "2026-01" }], or an object of columns, { month: ["2026-01"] }` |
| One row alone, `{ month: '2026-01', amount: 7069 }` | `"month" holds "2026-01", not a list of values: give a list of rows, [{ month: "2026-01" }], or an object of columns, { month: ["2026-01"] }` |
| Neither a list nor an object | `the data is null: give a list of rows, [{ month: "2026-01" }], or an object of columns, { month: ["2026-01"] }` |
| Two measures of one column, answered in rows | `two measures of "amount": rows cannot tell them apart, answer with columns` |

### Type: what to draw

Plain JSON: it is what an application saves.

```ts
export interface ChartSpec {
  kind: 'lines' | 'bars' | 'pie' | 'histogram' | 'ranks' | 'flows' | 'radar' | 'funnel'
    | 'gauge' | 'units' | 'heatmap'

  /**
   * Left out by a ranking without a period, drawn as a podium, by a gauge of one figure, and by
   * units whose parts are the series.
   */
  x?: Dimension
  y: Measure[]

  /**
   * One line, one color of bars, one row of a heatmap... per value of this column. In units, the
   * parts of each drawing, one drawing per value of X.
   */
  series?: Dimension

  /**
   * Names of the series, or of the first level of a pie, in the order wanted.
   * Default: that of the data.
   */
  order?: string[]

  /** Pie only: the levels after `x`, from the center outwards. */
  levels?: Dimension[]

  /** Adds the series up, in values or in % of the total. */
  stack?: 'values' | 'shares'

  /** Bars, upright or lying, and funnel, whose steps go down or to the right. Default: 'vertical'. */
  direction?: 'vertical' | 'horizontal'

  /**
   * Order of X: that of the provider (default), or the greatest value first.
   * Numbers and dates stay in their own order, unless 'value' is asked. A pie
   * of texts puts the greatest slice first, unless 'given' is asked.
   */
  sort?: 'given' | 'value'

  /** Ranking only: value of the first rank. Default: 'highest'. */
  best?: 'highest' | 'lowest'
}

export type Period =
  | 'century' | 'decade' | 'year' | 'half' | 'quarter' | 'month' | 'week'
  | 'day' | 'hour' | 'minute' | 'second' | 'millisecond' | 'microsecond'

/** Slices of one length, counted without a break from `origin`. */
export interface Slice {
  every: number
  unit: Period
  origin?: string
}

/** Part of a date, all years together. */
export type DatePart =
  | 'quarter' | 'month' | 'week' | 'monthday' | 'weekday'
  | 'hour' | 'minute' | 'second'

/** Classes of numbers, by their width or by their number. */
export interface Bins {
  /** Wins over the number of classes. */
  width?: number

  /**
   * At most, their width being round; exactly between two bounds given.
   * Default: that of the options of the histogram, 20.
   */
  count?: number

  /** Bounds: the rows beyond are left out, counted and told. */
  min?: number
  max?: number

  /** Classes without a row. Default: that of the options, 'zero'. */
  empty?: 'zero' | 'omit'
}

/** A column that groups the rows. */
export interface Dimension {
  field: string

  /** Dates only: one period, or a free slice. */
  step?: Period | Slice

  /** Dates only, in place of `step`. */
  part?: DatePart

  /** Dates only: bounds of the data. Default: read in them. */
  extent?: { from?: string; to?: string }

  /** Numbers only: classes, for X alone. A histogram has them unasked. */
  bins?: Bins

  /** Default: 'date' with a step, 'number' for numbers, else 'text'. */
  type?: 'number' | 'date' | 'text'

  /** Name shown. Default: that of the column. */
  label?: string
}

/** A figure per group. */
export interface Measure {
  field: string

  /** 'sum', 'avg'... Without it, the column is drawn as it is. */
  compute?: string

  /** Name shown. Default: that of the column. */
  label?: string
}
```

### Type: how to draw it

Plain JSON too. Every key is optional.

```ts
export interface ChartOptions {
  /** Follows its container (default), or keeps one size. */
  size?: 'container' | Size

  /** `false`: no tooltip, no guide, no keyboard, no click. Default: true. */
  interactive?: boolean

  colors?: string[]

  /** Color of some series, by their name; the others keep that of their rank. */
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

  /** Area under each line. Default: 'auto', when the lines are stacked. */
  area?: boolean | 'auto'

  /** Of the areas. Default: 0.25. */
  areaOpacity?: number

  /** Drawing of the points without a value. Default: 'cut'. */
  absent?: 'cut' | 'zero' | 'join' | 'dashed'

  /**
   * First and last slices of dates: drawn over the time the data cover
   * (default), or as the others, with a warning in the chart.
   */
  edges?: 'extent' | 'full'

  /**
   * Number of categories beyond which a chart says that it is hard to read;
   * 0, never. Dates do not count. Default: 50.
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

export interface Size {
  width: number
  height: number
}

/** The title or the subtitle, above the chart and its legend. */
export interface HeadingOptions {
  /** No room is taken without a text. */
  text?: string

  /** Default: 'left'. */
  align?: 'left' | 'center' | 'right'

  /** In pixels. Default: 16 for the title, 13 for the subtitle. */
  size?: number

  /** Default: true for the title, false for the subtitle. */
  bold?: boolean

  /** Default: that of the text for the title, of the axes for the subtitle. */
  color?: string
}
```

The marks:

```ts
export interface LineOptions {
  /** Default: 2. */
  width?: number

  /** Default: 'straight'. */
  curve?: 'straight' | 'smooth' | 'step'

  /** Default: 'none'. */
  points?: 'none' | 'all'
}

export interface BarOptions {
  /** Default: 40. */
  maxWidth?: number

  /** Corners, in pixels. Default: 1. */
  radius?: number
}

/** Classes of a histogram whose `bins` does not say otherwise. */
export interface HistogramOptions {
  /** Number of classes, at most. Default: 20. */
  classes?: number

  /** Classes without a row. Default: 'zero'. */
  empty?: 'zero' | 'omit'
}

export interface PieOptions {
  /** Share of the radius left empty; above 0, a donut. Default: 0. */
  hole?: number

  /**
   * In the hole: the total, the name of the figure, or both. Default: 'total'.
   * In a slice zoomed on, its name shows in place of that of the figure.
   */
  center?: 'none' | 'total' | 'title' | 'both'

  /** Default: 'outside', joined to the slice by a line. */
  labels?: 'outside' | 'inside' | 'none'

  /** Default: name and share. */
  content?: ('name' | 'value' | 'share')[]

  /**
   * Gathered as one slice: those under a share of their parent, and those
   * beyond a number. 0 turns a threshold off. Default: 0.02 and 8. Past the
   * number of colors, the smallest are gathered whatever the thresholds.
   */
  others?: { share?: number; count?: number }

  /** Rings shown. Default: 0, for all. */
  depth?: number
}

export interface RankOptions {
  /** Ranks shown. Default: 0, for all. */
  top?: number

  /** Share of the gap taken by the turn; 0 draws a straight line. Default: 0.5. */
  bend?: number

  /** Names at both ends (default), or at the right end alone. */
  names?: 'both' | 'end'

  /** Podium: gap with the first. Default: false. */
  gap?: boolean

  /** Thickness of the lines, in pixels. Default: 3. */
  width?: number

  /** Makes the other series lighter while one is read. Default: true. */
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

/** Gauge: one arc for a figure, or one ring per value of X, or per measure. */
export interface GaugeOptions {
  /**
   * Bounds of the dial. Default: 0, and the round number that follows the greatest figure, band and
   * target. A figure beyond them is drawn at the bound, and told.
   */
  min?: number
  max?: number | null

  /** Part of the circle that the dial takes, in degrees, from 90 to 360. Default: 270. */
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

  /** Rounded ends. Default: false. */
  round?: boolean

  /** Values written along the dial, with their ticks. Default: false. */
  ticks?: boolean

  /** Zones of the dial: the arc takes the color of the one that holds its figure. */
  bands?: GaugeBand[]

  /** Values to reach, marked across the rings. */
  targets?: GaugeTarget[]

  /** Figure written in the middle. Default: true. */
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

  /** Default: that of the texts. */
  color?: string
}

/** Outlines that the library knows, each one as a mark and as an arrangement. */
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

  /** Left, top, width and height, as the `viewBox` of an SVG. */
  box?: number[]
}

/** An image as a mark: its address, or a file as a `data:` address. */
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
  /** Default: 'circle'. */
  mark?: 'circle' | 'square' | OutlineName | OwnOutline | OwnImage

  /**
   * How the marks stand together: in rows, as seats around a circle or a half circle, in one group
   * or in one column per part, or inside an outline. Default: 'grid'.
   */
  layout?: 'grid' | 'circle' | 'half' | 'groups' | 'columns' | 'funnel' | OutlineName | OwnOutline

  /** What the marks count: the values (default), or the shares of a whole. */
  count?: 'value' | 'share'

  /**
   * Value of one mark. Default: 0, for the round number that keeps `most` marks at most; it is
   * then written under the drawing.
   */
  each?: number

  /** Default: 400. */
  most?: number

  /** Marks of a drawing of shares. Default: 100. */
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

  /** Seats: number of rows, which then decides of the hole. Default: 0, as the marks need. */
  rows?: number

  /** Turns the seats or an outline, clockwise, in degrees. Default: 0. */
  turn?: number

  /** Funnel: width of its tube and height of its tube, as shares of its own. Default: 0.28 and 0.4. */
  neck?: number
  tube?: number

  /**
   * 'groups' and 'columns': parts side by side. Default: 0, for as many as make the greatest groups,
   * and for all the columns.
   */
  across?: number

  /** 'groups' and 'columns': writes the name and the figure of each part under it. Default: true. */
  names?: boolean

  /** Room between two marks, as a share of their distance. Default: 0.15. */
  gap?: number
}

/** Heatmap: one cell per value of X and per series, its color telling its figure. */
export interface HeatOptions {
  /**
   * One row per series (default), or days as in a calendar: one column per week, one row per day
   * of the week, one block per year.
   */
  layout?: 'grid' | 'calendar'

  /** Default: 'square'. */
  shape?: 'square' | 'circle' | 'diamond' | 'hexagon'

  /**
   * One color, from light to full, or two on both sides of `middle`. Default: 'auto', two when the
   * figures stand on both sides of it.
   */
  scale?: 'auto' | 'one' | 'two'
  middle?: number

  /** Color above the middle, or the only one. Default: '', the first of the palette. */
  color?: string

  /** Color under the middle. Default: '', the one of the palette farthest from the other. */
  under?: string

  /** Number of colors on each side of the middle. Default: 0, as many as there are figures. */
  steps?: number

  /**
   * Bounds of the colors. Default: those of the figures. A figure beyond them takes the color of
   * the bound, and is told.
   */
  min?: number | null
  max?: number | null

  /** Stretches the cells over the room, instead of keeping them as wide as high. Default: false. */
  stretch?: boolean

  /** Between two cells, in pixels. Default: 2. */
  gap?: number

  /** Corners of the squares, in pixels. Default: 2. */
  radius?: number
}

export interface FlowOptions {
  /** Between the flows of a node, in pixels. Default: 0. */
  gap?: number

  /** Share of the gap between two nodes taken by the turn. Default: 0.7. */
  bend?: number

  /** Edge in the color of the background, seen where flows cross. Default: 1. */
  outline?: number

  /** Default: 0.45. */
  opacity?: number

  /** Between two nodes, in pixels. Default: 18. */
  nodeGap?: number

  /** Default: 12. */
  nodeWidth?: number
}
```

Around the marks:

```ts
export interface AxisOptions {
  title?: string

  /** Bounds. Default: null, read in the figures. */
  min?: number | null
  max?: number | null

  /**
   * Axis of the figures: starts at 0. Default: false; bars and areas do, unless
   * `min` or `max` says otherwise.
   */
  zero?: boolean
  scale?: 'linear' | 'log'
  grid?: boolean
  labels?: AxisLabelOptions
}

export interface AxisLabelOptions {
  /** When the labels do not fit. Default: 'auto', thinned for numbers and dates, else cut. */
  overflow?: 'auto' | 'thin' | 'rotate' | 'wrap' | 'truncate'

  /** Longest label once turned, in pixels. Default: 90. */
  maxSize?: number
}

/** Follows the pointer. */
export interface GuideOptions {
  /** On X, default: 'auto', a line for lines, a band for bars. On Y, default: 'none'. */
  line?: 'auto' | 'none' | 'solid' | 'dashed' | 'band'

  /** Value shown on the axis. Default: false. */
  label?: boolean
}

/** A fixed line: a target, a threshold, a date. */
export interface Reference {
  axis: 'x' | 'y'
  at: number | string
  label?: string

  /** Default: that of the text. */
  color?: string
}

export interface ValueLabelOptions {
  /** Default: 'none'. */
  show?: 'none' | 'all' | 'last' | 'extremes'

  /** A label that would cover another is hidden (default), or kept. */
  overlap?: 'hide' | 'keep'
}

export interface LegendOptions {
  /** Default: 'top'. */
  place?: 'top' | 'right' | 'bottom' | 'none'

  /** Shown for a single series too. Default: false. */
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

  /** Every series at that X (default), or the one pointed. */
  values?: 'all' | 'pointed'

  /** Order of the series (default), or the greatest value first. */
  order?: 'series' | 'value'

  /** Dark (default), or that of the page. */
  tone?: 'dark' | 'surface'

  /** Default: 0.85. */
  opacity?: number

  /** Color of the series. Default: true. */
  swatch?: boolean

  /** Default: false. */
  total?: boolean

  /** Share of the total, in %. Default: false. A pie always tells it. */
  shares?: boolean
}
```

### Type: where the figures come from

```ts
export interface DataProvider {
  /** What it can compute. */
  capabilities: {
    computes: string[]
    steps: Period[]

    /** Free slices, parts of dates, classes of numbers. Default: none. */
    slices?: boolean
    parts?: DatePart[]
    bins?: boolean
  }

  read(query: DataQuery, signal: AbortSignal): Promise<ChartTable>
}

export interface DataQuery {
  groups: Dimension[]
  measures: Measure[]
}

/** The answer: the groups, then the measures, in the order of the query. */
export interface ChartTable {
  columns: ChartColumn[]

  /** Indexes of the rows added for a period without data. */
  absent?: number[]

  /** First and last dates of the data, when X groups dates. */
  extent?: { from: string; to: string }

  /**
   * Bounds of the class of each row, when X groups numbers by classes. The
   * values of X are then the lower ones.
   */
  classes?: { from: number; to: number }[]

  /** What the drawing must tell: rows left out, result cut. */
  notes?: { code: string; count: number }[]
}

export interface ChartColumn {
  name: string
  type: 'number' | 'date' | 'text'
  values: Value[]
}
```

- The library never computes an aggregate: it asks. A `compute` the provider does not announce is an error that names it, never another figure in its place.
- `capabilities` lets the application offer only what its provider can do.
- `absent` tells the periods that the provider added. The drawing knows that they are empty, whatever value a table shows for them.
- `signal` stops a computation whose answer is no longer awaited.

### Type: the chart

```ts
export declare function createChart(
  element: HTMLElement,
  input: ChartInput,
): Chart

export type Value = number | string | null
export type Rows = Record<string, Value>[]
export type Columns = Record<string, Value[]>

/** Rows or columns, in the page. Groups and computes when `compute` asks. */
export declare function dataProvider(data: Rows | Columns): DataProvider

/** For a server that answers in rows. */
export declare function tableFromRows(rows: Rows, query: DataQuery): ChartTable

export interface ChartInput {
  spec: ChartSpec
  provider: DataProvider
  options?: ChartOptions

  /** Text of a value. A function, hence outside of the JSON. */
  format?: (
    value: number | string,
    field: string,
    place: 'axis' | 'tick' | 'tier' | 'share' | 'label' | 'tooltip' | 'weekday',
  ) => string

  /** Text of a message, in the language of the reader. Default: English. */
  describe?: (message: ChartMessage) => string | undefined
}

export interface ChartMessage {
  code: string
  values: Record<string, number | string>
}

/** Always told: never a wrong chart in silence. */
export type ChartState =
  | { state: 'waiting' | 'empty' }
  | { state: 'drawn'; series: DrawnSeries[] }
  | { state: 'error'; message: ChartMessage }

/** What a color stands for in the drawing: a series, a slice, a node. */
export interface DrawnSeries {
  name: string
  color: string
}

export interface Chart {
  /** Draws again with what changes, and reads the data only if needed. */
  update(change: Partial<ChartInput>): void

  /** The drawing as a text, for an export. */
  toSvg(size: Size): string

  /** Click on a mark. Returns the function that stops listening. */
  on(event: 'pick', listener: (picked: Picked) => void): () => void
  on(event: 'state', listener: (state: ChartState) => void): () => void

  destroy(): void
}

export interface Picked {
  x: Value
  series?: string

  /** Pie only: values of the levels after X, down to the slice clicked. */
  levels?: Value[]
}
```

The types of this section pass the TypeScript compiler in strict mode (2026-12-26). The mock-up of the study has the providers of the cases above: the tables and the messages shown here are what they give (2026-12-25). It has neither the free slices, the parts, the classes nor the pie, added on 2026-12-26.

## 5. Rendering

An interactive mock-up draws the kinds below and shows the code of each setting: [second section of the board](https://claude.ai/artifact/121D8ErMvPZnMYL2VAoRKY#abscisse), private to the maintainer. It is a prototype in plain JavaScript that follows section 4; run again as shown, its code gives the same drawing (2026-12-25).

### Exact shapes

A rounded shape blurs where a value ends **[decided]**. Bars have corners of 1 pixel, which can be set to 0; lines go straight from one value to the next. A smoothed line stays an option, off by default, as it shows values that do not exist between the points. The shares of a tooltip carry one decimal, so that they add up to 100% to a tenth or so.

### Static or responsive

Two settings, set apart: `size` follows the container, or keeps a width and a height; `interactive` at `false` gives a plain drawing, without tooltip, guide, keyboard nor click, for a report or an export. `toSvg` gives the same as a text.

### Tooltip and guides

- Tooltip, optional **[decided]**: `trigger` (what opens it: the pointer anywhere over the figures, a mark alone, nothing), `place` (where it stands: near the pointer, beside the mark, over it), `values` (every series at that X, or the one pointed), `order`, `total`, `shares`, `swatch` (color of the series), `tone` (dark as the tooltips of Prisme, by default, or that of the page), `opacity` (85% by default **[decided]**).
- Guides that follow the pointer: on X a line, dashed or not, or a band; on Y a line. Each can carry its value on the axis (`label`).
- Defaults **[decided]**: a vertical line on lines, a band on bars.
- **References**, another thing: fixed lines at a value or a date, with a label (target, threshold).
- The tooltip never leaves the window and never lies under the pointer. The arrows of the keyboard move it from one X to the next, or from one series to another; Home, End, Page Up and Page Down go further, Enter picks as a click does, Escape leaves.
- For a screen reader, the drawing is a slider along X: its name says what is drawn, its value the figures of the X read.
- The scale of the figures makes room for the fixed lines, unless its bounds are given: a line beyond them is told under the chart.
- A legend takes 30% of the drawing at most, and counts the names left out; the tooltip tells 24 series at most, the one pointed included.

### Room of the labels

The labels of an axis are measured, and the drawing takes the room left. When they do not fit, `labels.overflow` chooses: one in two and so on (default for dates and numbers), turned, on several lines, or cut with the whole text in the tooltip (default for categories). `maxSize` bounds the room they take.

### Labels of the values

None by default; all, the last of each line, or the lowest, set under its point, and the highest. A label that would cover another is left out. In a bar too short, it goes outside. Its color is that of the text, light or dark after its background.

### Points without a value

`absent` chooses, for lines and areas **[decided]**: line cut, down to 0, joined to the next point, or joined by a dashed line.

### Histogram

- A class holds its lower bound and leaves its upper one to the next class: 10 falls into 10 – 20. With a highest value given, the last class holds it, and ends there even if it is narrower.
- The bars touch, a pixel apart. The bounds are written under their edges, one in two, in five or in ten when there is no room for all; those given always are.
- The rows beyond the bounds, and those without a number, are counted under the chart.
- Slices of dates (`step`) make a histogram too, whose bars touch.

### Pie and donut

- Slices go clockwise from the top. A value of zero has no slice; a negative one is refused by a message.
- One ring per level. A slice of the first level has a color of its own, its children the same color more and more transparent, which works in light and in dark.
- A click on a slice made of others zooms in on it, a click at the center goes back. The keyboard does the same: left and right go around a ring, down goes outward, up goes inward, Enter opens or goes back.
- The labels outside stand in two columns, 16 pixels apart at least, each as near as it can be to its slice. For want of room, the pie shrinks down to half its size, then a label loses its share, then the end of its name; without the height for all, those of the smallest slices are left to the tooltip.
- A label inside is written flat, along the ring or along the radius, whichever its slice can hold first.
- The tooltip tells the figure, then its shares of its parent, of the circle and of the total.

### Rankings

Three charts answer three questions **[decided]**; the first and the last are in the mock-up of the study.

- **Who is first**: horizontal bars, the greatest first (`kind: 'bars', direction: 'horizontal', sort: 'value'`). Long labels have the room they need.
- **Who is on the podium**: a ranking without a period (`kind: 'ranks'`, no `x`): three steps, then the rest below, without bars.
- **Who overtakes whom**: one line per series, its rank at each period, 1 at the top (`kind: 'ranks'`), known as a bump chart. The library ranks the values it receives, equal values at the same rank; the tooltip recalls the value beside the rank, as a rank hides the gap between two series.

The drawing of the last follows [this ranking of languages](https://www.developpez.net/forums/attachments/p625907d1/a/a/a) **[decided]**: the periods at the top, the rank in a disc, the names at both ends, a line flat near each disc. With `ranks.top`, a series that leaves the first ranks ends in a short line, and one that comes back is joined by a dotted line passing below. The turn between two discs is a drawing, as is a straight line: no rank exists between two periods.

Equal series stand one under the other, with the same rank in their discs, in the order of the period before. Under the pointer, the line of a series passes over the others, which become lighter (`ranks.fade`). A podium counts the series it has no room for, and becomes three lines put forward in a frame narrower than 400 pixels.

A slope chart, which joins two dates by a straight line per series, is the kind `lines` with two values on X; it keeps the gaps that ranks hide.

### Sankey

`kind: 'flows'` reads the source in `x`, the target in `series` and the value in `y`. Two settings asked for: the gap between the flows of a node (`flows.gap`) and their elbow (`flows.bend`). No library of the board has both, read in their packages on 2026-12-25:

| Library | Gap between flows | Elbow |
|---|---|---|
| [ECharts](https://echarts.apache.org/en/option.html#series-sankey.lineStyle.curveness) 6.1.0 | no; between nodes, `nodeGap` | `lineStyle.curveness` |
| ApexSankey 1.16.2 (paid) | `edgeGap` | no |
| Unovis, G2, Carbon Charts, Plotly, Chart.js | no; between nodes | no |

The elbow asked for is that of [this notebook](https://observablehq.com/@eesur/where-does-ai-take-a-banks-workforce) **[decided]**, over `d3-sankey` with a drawing of its own: the flow goes straight, turns in the middle, then goes straight again. Drawn as one thick stroke along its middle line, it keeps its thickness in the turn; two edges drawn apart come closer there, and choke it. `flows.bend` is the share of the way taken by the turn. A turn too tight for a thick flow is widened as far as the room allows, or its inner edge would fold.

Two more traits come from it: the widest flows are drawn first, so that the thin ones pass over them, and each has a thin edge in the color of the background (`flows.outline`), so that a crossing reads as one over the other. At 0, the flows show through each other.

The names stand beside the nodes, at their left in the last column; `valueLabels.show` adds the figures. A name without room is cut, then left to the tooltip. The keyboard goes along a column with up and down, and follows the flows with left and right. A loop is refused by a message that names it, `Paris → Lyon → Paris`.

The thickness of a flow always follows its value. The gap lengthens the node, whose height then stands for its value plus the gaps: 0 by default, so that heights stay exact.

### Radar

`kind: 'radar'` puts one spoke per value of X, from the top and clockwise, and draws one outline per series. The figures go from the center outwards on the axis of the other kinds (`options.axes.y`): it starts at 0, unless a bound or a logarithmic scale says otherwise.

- Fewer than three spokes are refused by a message: there is no shape to compare.
- Where a figure is missing, `options.absent` decides, as for the lines. An outline that is cut is not filled.
- Several measures share one axis. Measures of different units are to be brought to one scale by the query.
- The pointer reads the spoke nearest to it by its direction, with every series.

### Funnel

`kind: 'funnel'` shows what is left of a quantity from one step to the next: a bar per value of X, as wide as its figure, around one middle. The steps follow the order of the rows, or that of their figures (`sort: 'value'`).

- `options.funnel.shares`: the share of the first step, on the right, and that of the step before, between both (default); one of them; or none.
- `direction`: the steps go down (`vertical`, default) or to the right (`horizontal`): the names are then over the bars, the figures and the shares of the first step under them.
- `options.funnel.joined`: a lighter shape joins each step to the next one.
- One figure, without series. A negative one is refused by a message; a step without a figure is left out and counted.
- The widest bar is that of the greatest figure, which is not always the first one: a step may grow.

### Gauge and radial bars

`kind: 'gauge'` places a figure between two bounds, on a dial. Without `x`, there is one ring per measure, hence a single one most often; with `x`, one ring per value, known as radial bars. They are one kind: the same dial, the same bounds, and the number of rings alone changes.

- `options.gauge.shape`: the length of an arc, or a needle, for one figure alone.
- The dial ends at `max`, else at the end of its zones, else at the round number after the greatest figure. A figure beyond the bounds is drawn at the bound, written whole, and told under the chart. The arc starts at 0 when the dial goes below it.
- `bands` are the zones: the arc takes the color of the one that holds its figure, and the tooltip its name. `targets` are the values to reach, marked across the rings.
- `sweep` opens the dial from a quarter to the whole circle. Between 180 and 270 degrees, the names of several rings stand in the part left empty; otherwise the legend has them.
- With rounded ends (`round`), the figure is at the middle of the round, as are the bounds.

The rings nearer to the center are shorter for the same figure: angles compare, lengths do not. Horizontal bars compare better, and stay the proposal of a reader in doubt.

### Units, waffle

`kind: 'units'` draws one mark per unit, or per round number of them, told under the chart (`1 mark = 50`). The marks of a value have its color. Three choices are independent:

- **What the marks count** (`count`): the values, or the shares of a whole. Shares take 100 marks (`total`), given by the greatest remainders, so that their number is exact; a part with a value keeps one mark at least. `whole` gives the whole that the parts are taken from, the rest being gray.
- **How they stand** (`layout`): in a grid, as seats around a circle or in a half circle, in one group or one column per value, or inside an outline: a funnel, ten outlines of the library, or the path of an SVG.
- **What they are** (`mark`): a circle, a square, one of the same ten outlines, the path of an SVG, or an image. An image is given by its address, or by a file written in a `data:` address; it is filled with the color of its part unless `tint` is false, so that the parts are still told apart. Only images of the page, of the web (`http`, `https`) or `data:image/` are accepted. A browser runs no script in an image shown this way. An export of the chart keeps the address: a program that opens it without the network shows only the images written in it.

Every arrangement has its settings, each one chosen after the room and the marks when it is left alone:

| Arrangement | Settings |
|---|---|
| Seats, `circle` and `half` | `sweep`, `hole`, `rows`, `turn`, `fill` |
| `grid` | `columns`, `fill` |
| `groups` | `across`, `names` |
| `columns` | `columns` (marks of a row of each one), `across`, `names` |
| `funnel` | `neck`, `tube`, `turn`, `fill` |
| Outlines | `turn`, `fill`, or a path of one's own |

`gap` sets the room between the marks in all of them.

The **waffle** is `layout: 'grid'`, `mark: 'square'`, `count: 'share'`. With a series, each value of X has its own drawing, all with the same value of a mark: dates on X give one waffle per period.

The outlines were drawn for Abscisse. The unit chart and the waffle of ApexCharts are paid kinds, outside its free license: their behaviours were read in their documents, neither their code nor their drawings.

A negative figure is refused, and more than 5,000 marks too.

### Heatmap

`kind: 'heatmap'` puts a column per value of X, a row per series, and tells the figure of each cell by its color.

- The color goes from light to full as an opacity over the background, so that light and dark pages each have their own light end. With figures on both sides of `middle` (0), a second color, the farthest in the palette, takes those under it; both sides are on one scale, so that two equal gaps have the same strength.
- `steps` cuts the scale into a few colors, `min` and `max` bound it. The strip of the legend writes its bounds, and shows the figure under the pointer.
- A cell without data is gray, and the legend says so: it is neither 0 nor the lowest figure.
- `shape`: squares, or cells stretched over the room with `stretch`; hexagons are regular and shifted by half a cell; circles and diamonds.
- `layout: 'calendar'` puts days on X in columns of weeks and rows of weekdays, from Monday, one block per year.

The waffle and the heatmap look alike and answer two questions: the squares of a waffle are counted, the cells of a heatmap are read by their color. Hence two kinds, which share neither their data nor their settings.

## 6. Kinds

Every kind considered. The others of the table were compared too, as they weighed in the choice of the library.

| Kind | Settings | Drawing |
|---|---|---|
| Lines | X (date or number), one or several Y, a column of series | none; reduced when the points outnumber the pixels (section 7) |
| Lines with areas | as lines | the area under each line, light enough to see those behind |
| Stacked lines | X, one or several Y, a column of series | the areas add up; in values, or in % of the total of each X (shares) |
| Ranking | category, value; or a date too | horizontal bars, the greatest first; or the rank of each series at each date |
| Bars | X (category), one or several Y, a column of series, side by side, stacked, or stacked in % (shares) | none |
| Pie | label, value | the smallest slices gathered as "Autres" past a number of slices |
| Histogram | one column of numbers or dates, number of classes | counts the rows of each class |
| Pie with levels | labels from the center outwards, value | one ring per level, each part under its parent |
| Heatmap | X and a column of series, value; or days alone | one cell per pair, or per day of a calendar, its color stronger as the value grows |
| Gauge, radial bars | one Y; or X (category) and one Y; or several Y | one arc per figure between two bounds, or a needle |
| Units, waffle | label, value; or a date too | one mark per unit, in a grid, around a circle or inside an outline |
| Box plot | category, one column of numbers | median, quartiles, extent and outliers of each category |
| Violin plot | category, one column of numbers | the density of the values of each category: it shows two humps where a box plot hides them |
| Scatter plot | X, Y (numbers), a column of series | one point per row |
| Radar | X (category), one or several Y, a column of series | one spoke per category, one outline per series |
| Funnel | X (steps), one Y | one bar per step, its share of the first one and of the one before |
| Sankey | source, target, value: one row per flow | the width of each flow follows its value; gap and elbow of the flows are settings |
| Map | code of an area, or coordinates; value | the area colored by its value (section 8) |

A bar chart shows a value per category, already in the result; a histogram counts the rows by class of values.

The kinds seen in the other libraries will join over time **[decided]**. First noted: the [unit chart](https://apexcharts.com/docs/chart-types/unit-chart/) of ApexCharts, one mark per unit of value, as a grid (waffle) or as pictograms. It is a paid kind there, outside the free license. Then the **radar**, made on 2026-12-27 (section 5). The **funnel** was made on the same day (section 5). The **gauge**, the **units** with their waffle, and the **heatmap** were made then too (`docs/roadmaps/ABSCISSE-KINDS.md`, section 5).

## 7. Large results

A notebook has no row limit. A line of 1 million points is reduced to what the screen can show, keeping the lowest and the highest value of each step, so that no peak disappears; the chart says that it is reduced. Bars and pies of too many categories say so, rather than draw an unreadable picture.

## 8. Maps

A map colored by value, of known areas or of areas given by their coordinates **[decided]**. The rest of this section is a proposal.

### Known areas

| Areas | Source | License |
|---|---|---|
| Continents, countries of the world and of Europe | [Natural Earth](https://www.naturalearthdata.com/about/terms-of-use/) | public domain |
| France: 18 regions, 101 departments, 333 arrondissements, 2,056 cantons, 34,877 communes, 45 municipal arrondissements | [ADMIN EXPRESS COG CARTO](https://www.data.gouv.fr/datasets/admin-express/) of IGN | Licence Ouverte 2.0 |

- The numbers of areas were read from the [service of IGN](https://data.geopf.fr/wfs/ows?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetCapabilities) on 2026-12-25. The 45 municipal arrondissements are those of Paris (20), Lyon (9) and Marseille (16).
- The areas of [Eurostat](https://ec.europa.eu/eurostat/web/gisco/geodata/administrative-units) are set aside: its terms exclude commercial use.
- The outlines weigh: a [version simplified for small scales](https://www.data.gouv.fr/datasets/66fa71e97cb6aae7e2ea088b) with communes, departments, regions and intercommunalities still takes 57 MB. The executable carries the large maps alone, continents, countries, regions and departments; the others are fetched on demand, in several levels of precision to choose from **[decided]**.

**Variants** are made from one set of outlines, by merging areas that share a border ([`topojson-client`](https://github.com/topojson/topojson-client#merging)): Corsica whole (20) or in two (2A, 2B), Paris, Lyon and Marseille whole or by arrondissement, overseas departments shown in boxes or left out. A variant is a list of merges, not another file.

**Joining the rows to the areas** goes by code (ISO 3166 for countries, INSEE for France), as names vary in spelling and are shared between communes. The codes have traps: `01` read as the number 1, `2A` which is not a number, `75056` for Paris and `75101` to `75120` for its arrondissements, communes merged from one year to the next. The rows whose code finds no area are counted and told, as those out of the bounds of a histogram are.

### Areas by coordinates

- Points: two columns, X and Y. Areas: a column of [GeoJSON](https://datatracker.ietf.org/doc/html/rfc7946) or WKT, the forms the spatial functions of the engines give.
- The system of coordinates is a setting, named by its EPSG code: WGS 84 (4326), Lambert-93 (2154), and so on. It is never guessed: the same pair of numbers falls elsewhere in another system. [`proj4`](https://github.com/proj4js/proj4js) 2.23.0 (MIT) converts to WGS 84.

### Drawing

- `d3-geo` 3.1.2 (ISC) projects and draws in SVG. The projection of the drawing is another setting than the system of the coordinates; one that keeps the areas suits a map colored by value, as Mercator enlarges the north.
- A color suits a rate or a share; a count is better shown by a circle, whose size follows it, since a large area catches the eye whatever its value.
- 34,877 communes in SVG remain to be measured; a canvas may be needed for them.
- Abscisse knows no country: the outlines come from a provider, as the figures do. The French maps can then be published apart.

### Open question

- Levels of precision of the maps fetched on demand: how many, and their sizes, to measure.

## 9. In public

Another subject, with a roadmap of its own once the first version is done **[decided]**. What was already said of it:

- **Repository** `sfaut/abscisse`, created by the maintainer, whose root is `packages/abscisse/` with its history.
- **npm**, free for a public package. The maintainer creates an account protected by two factors and makes the first publication; the CI makes the next ones, on a tag and with their agreement. `abscisse` was free on 2026-12-26; npm may refuse it, as it asks for [names that do not resemble others](https://docs.npmjs.com/package-name-guidelines) and `abscissa` is in its registry. Fallback: `@sfaut/abscisse`.
- **Two forms**: modules, and a single file, D3 included, for a page without a build. Versions of its own, `v0.x` then `v1.0.0`.
- **Site** on GitHub Pages, `sfaut.github.io/abscisse`, in English, in a modern technical style, among three proposals:
    - presentation, with real charts to handle;
    - documentation: start, one page per kind, providers, wrappers, options drawn from the types;
    - playground, without a server: data (examples, CSV or JSON pasted) and options on one side, chart on the other; code to copy, SVG, link to share. The link holds the data, which the page says, and never runs code.
- **Code of the site** in `site/` of the same repository, with a `package.json` of its own, out of the npm package. VitePress is proposed, over Vue and Vite.
- **Other wrappers**, in order: React; Alpine (`x-abscisse`), which serves Livewire too, whose updates of the page must leave the chart in place (`wire:ignore`); Svelte, Angular and Solid on demand.

## 10. Beside the charts

To think about later: what the library can offer in addition to drawing charts.

- **Palettes at random**, from a seed: the same seed gives the same palette. Made: `randomPalette(seed, count)` of `abscisse/palette` draws 48 colors for each place, and keeps the farthest from those already there, for every reader, color-blind ones included. Over 50 seeds of 8 colors, the two closest are always more than 7 apart (OKLab distance × 100), and the contrast with both backgrounds above 2.5 (`packages/abscisse/tests/palette.test.ts`).
- **Known palettes** and what they are worth for the eye, in `abscisse/palette`:

  | Palette | Source of the colors |
  |---|---|
  | Tableau 10, Observable, D3 and Plotly (Category10), ColorBrewer Dark2 | [`d3-scale-chromatic`](https://github.com/d3/d3-scale-chromatic/tree/main/src/categorical), read on 2026-12-27 |
  | ECharts 6 | [`tokens.ts`](https://github.com/apache/echarts/blob/master/src/visual/tokens.ts), read on 2026-12-27 |
  | Okabe-Ito | [Color Universal Design](https://jfly.uni-koeln.de/color/), its black replaced with a gray |
  | Metabase, Power BI, Excel | not confirmed by a source yet |
- **Helpers by theme**, various: list to make. The parts that the charts already use are candidates, such as the grouping of dates, the shades of a palette, the color of a text over a background.
