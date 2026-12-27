# Abscisse

Charts drawn in SVG from plain JSON, without a framework: lines, bars, pie and donut, histogram, ranking, radar, funnel, Sankey, gauge and radial bars, units and waffle, heatmap. The charts follow the size of their container, the light and dark modes of the page, and the format of numbers and dates that the page gives.

Abscisse is written for [Prisme](../../README.md) and knows nothing of it. It is not on npm yet: it is used from this repository, or from the files of `npm run build`, which need its dependencies `d3-scale`, `d3-shape` and `d3-sankey`.

## First chart

A chart is made of **what** to draw (`spec`), **where** the figures come from (`provider`) and, if needed, **how** to draw it (`options`).

```html
<div id="sales" style="height: 20rem"></div>

<script type="module">
  import { createChart, dataProvider } from 'abscisse'

  const rows = [
    { month: '2026-01', country: 'France', amount: 4155 },
    { month: '2026-01', country: 'Belgium', amount: 2914 },
    { month: '2026-02', country: 'France', amount: 5073 },
    { month: '2026-02', country: 'Belgium', amount: 3120 },
  ]

  createChart(document.getElementById('sales'), {
    spec: {
      kind: 'lines',
      x: { field: 'month' },
      y: [{ field: 'amount' }],
      series: { field: 'country' },
    },
    provider: dataProvider(rows),
    options: { title: { text: 'Sales' }, tooltip: { total: true } },
  })
</script>
```

`createChart` returns the chart: `update` changes a part of its input, `on('pick', …)` tells the point clicked, `on('state', …)` its state, `toSvg` gives the drawing as a text, and `destroy` takes it away.

## Kinds

| `kind`      | Draws                                                 | Settings of its own |
| ----------- | ----------------------------------------------------- | ------------------- |
| `lines`     | Lines, areas, stacked by values or by shares          | `options.line`      |
| `bars`      | Bars, vertical or horizontal, side by side or stacked | `options.bar`       |
| `pie`       | Pie and donut, on one or several levels               | `options.pie`       |
| `histogram` | Number of rows by class of a number                   | `options.histogram` |
| `ranks`     | Ranks along X, or a podium                            | `options.ranks`     |
| `radar`     | One spoke per value of X, one outline per series      | `options.line`      |
| `funnel`    | What is left of a quantity, step after step           | `options.funnel`    |
| `flows`     | Sankey: flows from a source to a target               | `options.flows`     |
| `gauge`     | A figure on a dial, or one ring per value             | `options.gauge`     |
| `units`     | One mark per unit: waffle, assembly, pictograms       | `options.units`     |
| `heatmap`   | Two dimensions and a color, or days in a calendar     | `options.heat`      |

Every setting has a default. They are described where they are declared: `src/contracts/spec.ts` and `src/contracts/options.ts`.

## Figures

`dataProvider` takes rows (`[{ month: '2026-01', amount: 7069 }]`) or columns (`{ month: ['2026-01'], amount: [7069] }`). It draws the values as they are, or computes them when the `spec` asks:

```js
const spec = {
  kind: 'bars',
  x: { field: 'day', step: 'month' },
  y: [{ field: 'amount', compute: 'sum' }],
}
```

It computes `sum`, `avg`, `count`, `min` and `max`. Another source, a server for example, is an object with a `read` method, as `DataProvider` of `src/contracts/data.ts` says.

What cannot be drawn shows a message in place of the chart, never a wrong chart: several values for one point without a computation, an unknown column, columns of different lengths.

## In Vue

```vue
<script setup>
import { Abscisse } from 'abscisse/vue'
</script>

<template>
  <Abscisse :spec :provider :options @pick="filterOn" />
</template>
```

## In plain HTML, or another framework

`abscisse/element` defines `<abscisse-chart>`. `spec`, `options` and `data` are attributes in JSON; `spec`, `provider`, `options`, `format` and `describe` are properties. Its events are `abscisse-pick` and `abscisse-state`.

```html
<script type="module">
  import 'abscisse/element'
</script>

<abscisse-chart
  style="height: 20rem"
  spec='{"kind": "bars", "x": {"field": "country"}, "y": [{"field": "amount"}]}'
  data='[{"country": "France", "amount": 4155}, {"country": "Belgium", "amount": 2914}]'
></abscisse-chart>
```

## Colors, languages

- The colors of the series are `options.colors`. `abscisse/palette` holds palettes, a generator of random ones, and the measures of their contrast and of their distance for a color-blind reader.
- The colors of the frame are CSS variables, set on the container or above it: `--abscisse-text`, `--abscisse-muted`, `--abscisse-axis`, `--abscisse-surface`, `--abscisse-warning`, `--abscisse-error`, `--abscisse-tooltip-surface`, `--abscisse-tooltip-text`.
- `format` writes the values and `describe` the messages, in the language of the reader. Without them, values are written as they are, and messages are in English.

## Development

```
npm run examples            # page of examples
npm test -- --run           # tests
npm run type-check
npm run lint
npm run format
npm run build               # dist/: the core, abscisse/vue, abscisse/element, abscisse/palette
```

The work, its decisions and its steps are in [`docs/roadmaps/ABSCISSE.md`](../../docs/roadmaps/ABSCISSE.md).

## License

[MIT](LICENSE)
