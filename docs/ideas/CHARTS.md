# Charts

This document gathers the ideas for drawing a result as a chart, in a cell of a notebook (`docs/ideas/NOTEBOOK.md`) and in an editor, and the questions still open. Nothing is implemented. Settled points are marked **[decided]**, the others are proposals.

## 1. Kinds

Four kinds first **[decided]**: lines, pie, bars, histogram.

| Kind | Settings | Drawing |
|---|---|---|
| Lines | X (date or number), one or several Y, a column of series | none; reduced when the points outnumber the pixels (section 3) |
| Bars | X (category), one or several Y, a column of series, side by side or stacked | none |
| Pie | label, value | the smallest slices gathered as "Autres" past a number of slices |
| Histogram | one column of numbers or dates, number of classes | counts the rows of each class |

A bar chart shows a value per category, already in the result; a histogram counts the rows by class of values.

## 2. Computations

Two uses **[decided]**:

- **The SQL gives an aggregate**: the chart draws its rows as they are.
- **The SQL gives raw rows**: the chart groups them and computes, as the Pivoteur does, to see them at once.

Proposal: the engine of the Pivoteur (`crates/pivot`) computes for both, and the library only draws. It already groups by the values of a column or by a precision of its dates, with `COUNT`, `SUM`, `AVG`, `MIN` and `MAX`. The settings of a chart gain an aggregate, "None" for the first use. A histogram asks one thing it lacks: classes of numbers. The figures of a chart and of a pivot table are then the same.

## 3. Large results

A notebook has no row limit. A line of 1 million points is reduced to what the screen can show, keeping the lowest and the highest value of each step, so that no peak disappears; the chart says that it is reduced. Bars and pies of too many categories say so, rather than draw an unreadable picture.

## 4. Library

Sizes measured on 2026-12-25, limited to the four kinds (`docs/reference/PERFORMANCES.md`, chapter 25). They weigh little in the choice: the page is served by Prisme on the same machine.

| Library | License | Size, gzip | Pie | Histogram | Drawing and theme |
|---|---|---|---|---|---|
| [Unovis](https://unovis.dev/) 1.9.0 | Apache-2.0 | 70 KB | yes: a ring whose `arcWidth` is 0 | bars, once the classes are computed | SVG, components for Vue, theme by CSS variables |
| [Vega-Lite](https://vega.github.io/vega-lite/) 6.5.0 | BSD-3-Clause | 315 KB | yes | yes, with its own aggregates | SVG; a grammar in JSON |
| [ECharts](https://echarts.apache.org/) 6.1.0 | Apache-2.0 | 209 KB | yes | bars, once the classes are computed | SVG possible, a theme of its own |
| [Chart.js](https://www.chartjs.org/) 4.6.4 | MIT | 69 KB | yes | bars, once the classes are computed | canvas, an image once printed |
| [Observable Plot](https://observablehq.com/plot/) 0.6.19 | ISC | 107 KB | **no** | yes | SVG |
| [Plotly](https://plotly.com/javascript/) basic 4.4.0 | MIT | 405 KB | yes | not in this bundle | SVG, the heaviest |
| Modules of [D3](https://d3js.org/) | ISC | 23 KB | to write | to write | SVG; axes, legends and tooltips to write too |

[ApexCharts](https://apexcharts.com/) 8.10.1 is set aside: its free license stops at 2 million dollars of yearly resources of the user (its `LICENSE.md`).

Checked on 2026-12-25 in the packages; Vega-Lite drew the four kinds from raw rows. Proposal: **Unovis**, as it asks for no drawing of our own and reads the CSS variables of the theme; Vega-Lite if the engine of the Pivoteur were not to compute. To confirm by a prototype, later.

## 5. Open questions

1. The library, after the prototype.
2. Place of a chart. Two tracks to try: another view of the result, in place of the grid, or a cell of a notebook whose only role is the chart. A panel beside the Pivoteur is set aside.
3. Number of slices of a pie, and of classes of a histogram, by default.
