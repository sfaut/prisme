# Write a chart with Abscisse

A short guide for who writes charts in JSON, a person or a language model. A chart is an object of three parts: `spec`, what to draw; `data`, its figures; `options`, how to draw it, which can be left out.

```json
{
  "spec": {
    "kind": "bar",
    "x": { "field": "country" },
    "y": [{ "field": "amount", "compute": "sum" }],
    "sort": "value"
  },
  "data": [
    { "country": "France", "amount": 40 },
    { "country": "France", "amount": 35 },
    { "country": "Spain", "amount": 60 }
  ],
  "options": { "title": { "text": "Sales by country" } }
}
```

## Method

1. Choose the kind from the question (next section).
2. Name the columns: `x` groups, `y` measures, `series` gives the colors.
3. Several rows for one point? Add `compute` to each measure. One row per point? Leave it out.
4. Set in `options` only what was asked: every setting has a default that suits most charts.
5. Run `checkChart({ spec, data, options })`. It answers with the list of errors, each with its `path` and a `text` that says what to give. Correct them, and run it again until the list is empty.

`schema.json` holds every setting, its values, its limits and its default. A key that is not there is an error: never make one up.

## Which kind

| Question                                      | `kind`      | Takes                                                                                                                 |
| --------------------------------------------- | ----------- | --------------------------------------------------------------------------------------------------------------------- |
| How does it change over time?                 | `line`      | `x` a date or a number, `y`, `series` if needed                                                                       |
| Which is greater?                             | `bar`       | `x` a category, `y`, `series` if needed; `"sort": "value"`                                                            |
| Same, with long names                         | `bar`       | the same, with `"direction": "horizontal"`                                                                            |
| What are the parts of a whole, a few of them? | `pie`       | `x` the parts, one `y`; no `series`, but `levels` for rings                                                           |
| How is the total shared, date after date?     | `bar`       | `series`, with `"stack": "share"` (`line` works too)                                                                  |
| How are the values of a number spread?        | `histogram` | `x` the number, `y` with `"compute": "count"`                                                                         |
| Who overtakes whom?                           | `ranking`   | `x` a date, one `y`, `series` the names                                                                               |
| Who is on the podium?                         | `ranking`   | one `y`, `series` the names, no `x`                                                                                   |
| What flows from where to where?               | `sankey`    | `x` the source, `series` the target, one `y`                                                                          |
| How do profiles compare on several criteria?  | `radar`     | `x` the criteria, three at least, `y`, `series` the profiles                                                          |
| How many are left at each step?               | `funnel`    | `x` the steps, in their order, one `y`; no `series`                                                                   |
| Where does a figure stand between two bounds? | `gauge`     | one `y`, no `x`; or `x` and one `y`, a ring per value; no `series`                                                    |
| How many units, one by one?                   | `unit`      | `x` the parts, one `y`; a waffle has the options `{ "unit": { "layout": "grid", "shape": "square", "by": "share" } }` |
| When, or where, is it high?                   | `heatmap`   | `x`, `series` the rows, one `y`                                                                                       |
| Which days are busy?                          | `heatmap`   | `x` with `"period": "day"`, one `y`, with the options `{ "heatmap": { "layout": "calendar" } }`                       |

A donut is a `pie` with `options.pie.hole` above 0. An area is a `line` with `options.line.area` at `true`.

`kind`, `x`, `y`, `series`, `levels`, `stack`, `sort` and `direction` belong to `spec`. Everything else is in `options`, under the name of the kind: `options.unit.layout`, `options.heatmap.layout`, `options.pie.hole`.

- Several measures in `y`, without `series`, give one line, or one bar, each.
- With `"direction": "horizontal"`, `x` stays the categories: `options.axes.x` is still their axis.
- `x` and `series` can read the same column: `part: "hour"` against `part: "day-of-week"`, for a heatmap of the week.
- `levels` adds rings around those of `x`: `[{ "field": "shelf" }]`.

## Data

- Rows, `[{ "month": "2026-01", "amount": 70 }]`, or columns of one length, `{ "month": ["2026-01"], "amount": [70] }`.
- A value is a number, a text or `null`. A number is not a text: `70`, never `"70"`.
- A date is a text, written year first: `"2026"`, `"2026-01"`, `"2026-01-31"`, `"2026-01-31 14:05"`.
- `compute` is `sum`, `avg`, `count`, `min` or `max`. Every measure has one, or none has.
- Dates already grouped, one row per month, need no `period`: give `"type": "date"` to `x`, so that its axis is one of dates.
- `period` and `part` group dates, `bins` groups numbers: all three need a `compute`.
  - `"period": "month"`: each month of each year. Also `{ "every": 10, "unit": "minute" }`.
  - `"part": "day-of-week"`: every Monday together, whatever the week. Written from 1 for Monday to 7: a page gives them their names by the function `format`.

```json
{
  "spec": {
    "kind": "line",
    "x": { "field": "sold_at", "period": "month" },
    "y": [{ "field": "amount", "compute": "sum", "label": "Sales" }],
    "series": { "field": "country" }
  },
  "data": [
    { "sold_at": "2026-01-04", "country": "France", "amount": 40 },
    { "sold_at": "2026-01-19", "country": "Spain", "amount": 60 },
    { "sold_at": "2026-02-03", "country": "France", "amount": 30 },
    { "sold_at": "2026-02-11", "country": "Spain", "amount": 50 }
  ],
  "options": { "line": { "points": "all" }, "tooltip": { "total": true } }
}
```

## Frequent settings

| Wish                           | `options`                                                                                    |
| ------------------------------ | -------------------------------------------------------------------------------------------- |
| Title                          | `{ "title": { "text": "Sales" } }`                                                           |
| Name of an axis                | `{ "axes": { "y": { "title": "Euros" } } }`                                                  |
| Axis from 0, or between bounds | `{ "axes": { "y": { "fromZero": true } } }`, `{ "axes": { "y": { "min": 0, "max": 100 } } }` |
| Logarithmic axis               | `{ "axes": { "y": { "scale": "log" } } }`                                                    |
| Target, threshold              | `{ "references": [{ "axis": "y", "at": 50, "label": "Target" }] }`                           |
| Figures on the marks           | `{ "valueLabels": { "show": "all" } }`                                                       |
| Legend elsewhere, or none      | `{ "legend": { "place": "right" } }`, `{ "legend": { "place": "none" } }`                    |
| Color of one series            | `{ "colorsByName": { "France": "#217bf4" } }`                                                |
| Smooth lines                   | `{ "line": { "curve": "smooth" } }`                                                          |
| Donut                          | `{ "pie": { "hole": 0.6 } }`                                                                 |
| Zones of a gauge               | `{ "gauge": { "max": 100, "zones": [{ "from": 0, "to": 50, "color": "#16a34a" }] } }`        |

Colors are hexadecimal (`#217bf4`) or variables of the page (`var(--accent)`), never names. The settings of a kind stand under its name: `options.bar`, `options.pie`, `options.gauge`…

## Draw it

In a page, from a CDN, without anything to install:

```html
<abscisse-chart id="chart" style="height: 20rem"></abscisse-chart>

<script type="module">
  import 'https://cdn.jsdelivr.net/npm/abscisse@0.1.0'

  Object.assign(document.getElementById('chart'), {
    spec: { kind: 'bar', x: { field: 'country' }, y: [{ field: 'amount' }] },
    data: [
      { country: 'France', amount: 75 },
      { country: 'Spain', amount: 60 },
    ],
  })
</script>
```

The other ways, with npm and in Vue, are in the README. A chart takes the size of its container, which needs a height.
