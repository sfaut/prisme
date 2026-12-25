# Charts

This document gathers the ideas for drawing a result as a chart, in a cell of a notebook (`docs/ideas/NOTEBOOK.md`) and in an editor, and the questions still open. Nothing is implemented. Settled points are marked **[decided]**, the others are proposals.

## 1. Kinds

Four kinds first **[decided]**: lines, pie, bars, histogram.

| Kind | Settings | Computation |
|---|---|---|
| Lines | X (date or number), one or several Y, a column of series | none; reduced when the points outnumber the pixels (section 3) |
| Bars | X (category), one or several Y, a column of series, side by side or stacked | none |
| Pie | label, value | the smallest slices gathered as "Autres" past a number of slices |
| Histogram | one column of numbers or dates, number of classes | counts the rows of each class |

A bar chart shows a value per category, already in the result; a histogram counts the rows by class of values.

## 2. Computations

A chart draws a result; its aggregates are written in SQL or made by the Pivoteur. The histogram is the exception: its classes are counted by the chart, on the whole result, by DuckDB in a notebook.

## 3. Large results

A notebook has no row limit. A line of 1 million points is reduced to what the screen can show, keeping the lowest and the highest value of each step, so that no peak disappears; the chart says that it is reduced. Bars and pies of too many categories say so, rather than draw an unreadable picture.

## 4. Library

Sizes measured on 2026-12-25, limited to the four kinds (`docs/reference/PERFORMANCES.md`, chapter 25). They weigh little in the choice: the page is served by Prisme on the same machine.

| Library | License | Size, gzip | For | Against |
|---|---|---|---|---|
| [Observable Plot](https://observablehq.com/plot/) 0.6.19 | ISC | 107 KB | draws in SVG, sharp in print; axes, stacks, classes of the histogram, tooltips | no pie (none among its exports), to draw with `d3-shape`, on which `d3` it already relies |
| [ECharts](https://echarts.apache.org/) 6.1.0 | Apache-2.0 | 209 KB | the four kinds, SVG possible | a theme and a system of options of its own |
| [Chart.js](https://www.chartjs.org/) 4.6.4 | MIT | 69 KB | the four kinds but the histogram, simple | draws in a canvas, an image once printed |
| [Vega-Lite](https://vega.github.io/vega-lite/) 6.5.0 | BSD-3-Clause | 315 KB | a grammar of charts, SVG possible | the heaviest |
| Modules of [D3](https://d3js.org/) | ISC | 23 KB | full control, SVG | axes, legends and tooltips to write and maintain |

Proposal: Observable Plot, with `d3-shape` for the pie, confirmed by a prototype in the theme of Prisme, light, dark and printed.

## 5. Open questions

1. The library, after the prototype.
2. Place of a chart in an editor: a panel beside the Pivoteur, or another view of the result tab?
3. Number of slices of a pie, and of classes of a histogram, by default.
