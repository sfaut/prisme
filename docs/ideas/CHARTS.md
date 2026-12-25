# Charts

This document gathers the ideas for drawing a result as a chart, in a cell of a notebook (`docs/ideas/NOTEBOOK.md`) and in an editor, and the questions still open. Nothing is implemented. Settled points are marked **[decided]**, the others are proposals.

## 1. Kinds

Four kinds first **[decided]**: lines, pie, bars, histogram. A Sankey diagram is a strong plus, which weighs in the choice of the library.

| Kind | Settings | Drawing |
|---|---|---|
| Lines | X (date or number), one or several Y, a column of series | none; reduced when the points outnumber the pixels (section 3) |
| Bars | X (category), one or several Y, a column of series, side by side or stacked | none |
| Pie | label, value | the smallest slices gathered as "Autres" past a number of slices |
| Histogram | one column of numbers or dates, number of classes | counts the rows of each class |
| Sankey | source, target, value: one row per flow | the width of each flow follows its value |

A bar chart shows a value per category, already in the result; a histogram counts the rows by class of values.

## 2. Computations

Two uses **[decided]**:

- **The SQL gives an aggregate**: the chart draws its rows as they are.
- **The SQL gives raw rows**: the chart groups them and computes, as the Pivoteur does, to see them at once.

The engine of the Pivoteur (`crates/pivot`) computes for both, and the library only draws **[decided]**. It already groups by the values of a column or by a precision of its dates, with `COUNT`, `SUM`, `AVG`, `MIN` and `MAX`. The settings of a chart gain an aggregate, "None" for the first use. A histogram asks one thing it lacks, classes of numbers: they are added to the Pivoteur itself **[decided]** (`docs/roadmaps/PIVOTER.md`), where the editors profit from them too. The figures of a chart and of a pivot table are then the same.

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

### Licenses of Apex

Read on 2026-12-25 in the `LICENSE.md` of the packages.

- [ApexCharts](https://apexcharts.com/license) 8.10.1: a free project under an OSI license, distributed free of charge, without a paid edition, and kept by an individual, may include and redistribute it, and let its users build charts. Prisme, under MIT, answers these conditions as it is. Two consequences: the right ends if a paid edition appears, and a user of Prisme whose organization reaches 2 million dollars of yearly resources needs a paid license of their own.
- ApexSankey 1.16.2, the Sankey of the same publisher: a paid license for everyone, free projects included. ApexCharts itself has no Sankey.

### Trial

Unovis, ECharts and ApexCharts drew the same data with the same colors on 2026-12-25, in light, dark and printed to PDF (all three in SVG: no image in the file). [Board of the charts](https://claude.ai/artifact/121D8ErMvPZnMYL2VAoRKY), private to the maintainer.

| | Unovis | ECharts | ApexCharts |
|---|---|---|---|
| Sankey | yes, with the value under the name | yes | no |
| Pie | no label on the slices | names, with leader lines | percentages in the slices |
| Axes | bounds and graduations given by our code, else a bar touched the top and the last ones the edge | rounded alone | rounded alone |
| Tooltip | content written by our code | ready | ready |
| Light and dark | follows the CSS variables | colors given resolved, redrawn at the change | colors given resolved, redrawn at the change |

A chart drawn for the screen was cut at the right edge of a narrower page, for Unovis and ECharts: a report draws its charts at the width of the paper before printing.

Proposal: **ECharts**. It asks for the least code of our own at the start and has the five kinds; its cost is the redraw at the change of theme.

## 5. Open questions

1. The library: ECharts, Unovis or ApexCharts?
2. Place of a chart. Two tracks to try: another view of the result, in place of the grid, or a cell of a notebook whose only role is the chart. That cell reads the result of a SQL cell whose grid may stay hidden, so that a report shows the chart alone **[decided]**. A panel beside the Pivoteur is set aside.
3. Number of slices of a pie, and of classes of a histogram, by default.
