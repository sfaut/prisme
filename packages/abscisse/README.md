# Abscisse

Charts drawn in SVG from plain JSON, without a framework: lines, bars, pie and donut, histogram, ranking, radar, funnel, Sankey, gauge and radial bars, units and waffle, heatmap. The charts follow the size of their container, the light and dark modes of the page, and the format of numbers and dates that the page gives.

## Install

Nothing to install, from a CDN: one file, D3 included, which also defines the element `<abscisse-chart>`.

```html
<!doctype html>
<meta charset="utf-8" />
<div id="sales" style="height: 20rem"></div>

<script type="module">
  import { createChart } from 'https://cdn.jsdelivr.net/npm/abscisse@0.1.0'

  createChart(document.getElementById('sales'), {
    spec: { kind: 'bar', x: { field: 'country' }, y: [{ field: 'amount' }] },
    data: [
      { country: 'France', amount: 4155 },
      { country: 'Belgium', amount: 2914 },
    ],
  })
</script>
```

`https://unpkg.com/abscisse@0.1.0` gives the same file. For an application with a build:

```
npm install abscisse
```

Abscisse is made of ES modules alone. It runs in Chrome and Edge 111, Firefox 115, Safari 16.4 and later, and, to compute or to check without drawing, in Node 20 and later.

## First chart

A chart is made of **what** to draw (`spec`), its figures (`data`) and, if needed, **how** to draw it (`options`).

```html
<div id="sales" style="height: 20rem"></div>

<script type="module">
  import { createChart } from 'abscisse'

  const rows = [
    { month: '2026-01', country: 'France', amount: 4155 },
    { month: '2026-01', country: 'Belgium', amount: 2914 },
    { month: '2026-02', country: 'France', amount: 5073 },
    { month: '2026-02', country: 'Belgium', amount: 3120 },
  ]

  createChart(document.getElementById('sales'), {
    spec: {
      kind: 'line',
      x: { field: 'month' },
      y: [{ field: 'amount' }],
      series: { field: 'country' },
    },
    data: rows,
    options: { title: { text: 'Sales' }, tooltip: { total: true } },
  })
</script>
```

`createChart` returns the chart: `update` changes a part of its input, `on('pick', …)` tells the point clicked, `on('state', …)` its state, `toSvg` gives the drawing as a text, and `destroy` takes it away.

## Kinds

| `kind`      | Draws                                                 | Settings of its own |
| ----------- | ----------------------------------------------------- | ------------------- |
| `line`      | Lines, areas, stacked by value or by share            | `options.line`      |
| `bar`       | Bars, vertical or horizontal, side by side or stacked | `options.bar`       |
| `pie`       | Pie and donut, on one or several levels               | `options.pie`       |
| `histogram` | Number of rows per bin of a number                    | `options.histogram` |
| `ranking`   | Ranks along X, or a podium                            | `options.ranking`   |
| `radar`     | One spoke per value of X, one outline per series      | `options.radar`     |
| `funnel`    | What is left of a quantity, step after step           | `options.funnel`    |
| `sankey`    | Flows from a source to a target                       | `options.sankey`    |
| `gauge`     | A figure on a dial, or one ring per value             | `options.gauge`     |
| `unit`      | One mark per unit: waffle, assembly, pictograms       | `options.unit`      |
| `heatmap`   | Two dimensions and a color, or days in a calendar     | `options.heatmap`   |

Every setting has a default. They are described in the types, which an editor shows, and in `schema.json`. [`GUIDE.md`](https://github.com/sfaut/prisme/blob/master/packages/abscisse/GUIDE.md) helps to choose a kind and shows the frequent settings; it is written for a language model as well.

## Data

`data` is one property, the same in a page, in Vue and in HTML. It takes rows (`[{ month: '2026-01', amount: 7069 }]`) or columns (`{ month: ['2026-01'], amount: [7069] }`). Their values are drawn as they are, or computed when the `spec` asks:

```js
const spec = {
  kind: 'bar',
  x: { field: 'day', period: 'month' },
  y: [{ field: 'amount', compute: 'sum' }],
}
```

It computes `sum`, `avg`, `count`, `min` and `max`. `data` can also be a source, which reads the figures elsewhere, on a server for example: an object with a `read` method, whose type is `DataSource`. `dataSource(rows)` makes one from rows or columns.

Rows changed in place are drawn again when they are given again: `chart.update({ data: rows })`.

What cannot be drawn shows a message in place of the chart, never a wrong chart: several values for one point without a computation, an unknown column, columns of different lengths.

## Check without drawing

`checkChart` takes what `createChart` takes, and gives every error at once, with the setting at fault. It needs no page: a form, a test, a server or a model that writes charts can use it. No error means that the chart can be drawn.

```js
import { checkChart } from 'abscisse'

const problems = await checkChart({
  spec: { kind: 'bar', x: { field: 'country' }, y: [{ field: 'total' }] },
  data: rows,
})
// [{ path: 'spec.y[0].field', text: 'no column "total": the rows have month, country, amount', … }]
```

The settings come first: once they are right, the figures are read. Without `data`, the settings alone are checked.

`abscisse/schema.json` is the [JSON Schema](https://json-schema.org/) of a chart, with the description, the values, the limits and the default of every setting. What depends on the kind, a Sankey that needs `series` for example, is told by `checkChart` alone.

## In Vue

```vue
<script setup>
import { AbscisseChart } from 'abscisse/vue'
</script>

<template>
  <AbscisseChart :spec :data :options @pick="filterOn" />
</template>
```

A row added to reactive data, taken away from them or changed draws the chart again, once for all the changes of a task. Watching every value takes a time: above some 10,000 rows, `shallowRef(rows)` or `dataSource(rows)` spares it, and the chart is drawn again when they are replaced. Reactive columns cost far less than reactive rows.

## In plain HTML, or another framework

`abscisse/element` defines `<abscisse-chart>`. `spec`, `data` and `options` are properties, or attributes in JSON; `format` and `describe` are properties. Its events are `abscisse-pick` and `abscisse-state`.

```html
<script type="module">
  import 'abscisse/element'
</script>

<abscisse-chart
  style="height: 20rem"
  spec='{"kind": "bar", "x": {"field": "country"}, "y": [{"field": "amount"}]}'
  data='[{"country": "France", "amount": 4155}, {"country": "Belgium", "amount": 2914}]'
></abscisse-chart>
```

## Colors, languages

- The colors of the series are `options.colors`. `abscisse/palette` holds palettes, a generator of random ones, and the measures of their contrast and of their distance for a color-blind reader.
- The colors of the frame are CSS variables, set on the container or above it: `--abscisse-text`, `--abscisse-muted`, `--abscisse-axis`, `--abscisse-surface`, `--abscisse-warning`, `--abscisse-error`, `--abscisse-tooltip-surface`, `--abscisse-tooltip-text`.
- `format` writes the values and `describe` the messages, in the language of the reader. A value that stands for a part of a date comes with it, `format(1, 'sold_at', 'label', 'day-of-week')`. Without them, values are written as they are, and messages and days of the week are in English.

## Development

With Node 22.18 or later:

```
npm run examples            # page of examples
npm test -- --run           # tests
npm run type-check
npm run lint
npm run format
npm test -- --run --update  # writes schema.json again, after a change of the settings
npm run build               # dist/: the four entries and the single file
```

Abscisse comes from [Prisme](https://github.com/sfaut/prisme), a SQL client, and knows nothing of it. Its changes are in the [changelog](https://github.com/sfaut/prisme/blob/master/packages/abscisse/CHANGELOG.md).

## License

[MIT](https://github.com/sfaut/prisme/blob/master/packages/abscisse/LICENSE). The single file holds modules of D3, whose licenses are in `dist/abscisse.licenses.md`.
