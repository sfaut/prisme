# Charts

This document gathers the ideas for drawing a result as a chart, in a cell of a notebook (`docs/ideas/NOTEBOOK.md`) and in an editor, and the questions still open. Nothing is implemented. Settled points are marked **[decided]**, the others are proposals.

## 1. Kinds

Four kinds first **[decided]**: lines, pie, bars, histogram. Stacked bars, a pie with several levels, a scatter plot and a Sankey diagram are compared too; the Sankey is a strong plus, which weighs in the choice of the library.

| Kind | Settings | Drawing |
|---|---|---|
| Lines | X (date or number), one or several Y, a column of series | none; reduced when the points outnumber the pixels (section 3) |
| Bars | X (category), one or several Y, a column of series, side by side or stacked | none |
| Pie | label, value | the smallest slices gathered as "Autres" past a number of slices |
| Histogram | one column of numbers or dates, number of classes | counts the rows of each class |
| Pie with levels | labels from the center outwards, value | one ring per level, each part under its parent |
| Scatter plot | X, Y (numbers), a column of series | one point per row |
| Sankey | source, target, value: one row per flow | the width of each flow follows its value |

A bar chart shows a value per category, already in the result; a histogram counts the rows by class of values.

## 2. Computations

Two uses **[decided]**:

- **The SQL gives an aggregate**: the chart draws its rows as they are.
- **The SQL gives raw rows**: the chart groups them and computes, as the Pivoteur does, to see them at once.

The engine of the Pivoteur (`crates/pivot`) computes for both, and the library only draws **[decided]**. It already groups by the values of a column or by a precision of its dates, with `COUNT`, `SUM`, `AVG`, `MIN` and `MAX`. The settings of a chart gain an aggregate, "None" for the first use. A histogram asks one thing it lacks, classes of numbers: they are added to the Pivoteur itself **[decided]** (`docs/roadmaps/PIVOTER.md`), where the editors profit from them too. The figures of a chart and of a pivot table are then the same.

The bounds of the classes are settings: a lowest and a highest value, and the classes without a row shown at 0 or left out **[decided]**. The rows out of the bounds are counted and told, never dropped in silence (proposal).

## 3. Large results

A notebook has no row limit. A line of 1 million points is reduced to what the screen can show, keeping the lowest and the highest value of each step, so that no peak disappears; the chart says that it is reduced. Bars and pies of too many categories say so, rather than draw an unreadable picture.

## 4. Library

Eight libraries drew the same eight charts, with the same data and colors, on 2026-12-25: [board of the charts](https://claude.ai/artifact/121D8ErMvPZnMYL2VAoRKY), private to the maintainer. Each was given the same care: its defaults first, then the settings needed to reach the same look.

### Kinds and technique

| Library | License | Technique | Pie with levels | Sankey | Size, gzip |
|---|---|---|---|---|---|
| [ECharts](https://echarts.apache.org/) 6.1.0 | Apache-2.0 | SVG or canvas, on choice | yes | yes | 219 KB |
| [Unovis](https://unovis.dev/) 1.9.0 | Apache-2.0 | SVG | yes | yes | 94 KB |
| [Plotly](https://plotly.com/javascript/) 4.4.0 | MIT | SVG, WebGL for some kinds | yes | yes | 1,436 KB |
| [AntV G2](https://g2.antv.antgroup.com/) 5.4.9 | MIT | canvas | two charts laid over each other | yes | 428 KB |
| [Chart.js](https://www.chartjs.org/) 4.6.4 | MIT | canvas | two rings, without labels | plugin [chartjs-chart-sankey](https://github.com/kurkle/chartjs-chart-sankey) 0.25.2, MIT | 82 KB |
| [Carbon Charts](https://charts.carbondesignsystem.com/) 1.27.28 | Apache-2.0 | SVG | no | yes | 154 KB |
| [Vega-Lite](https://vega.github.io/vega-lite/) 6.5.0 | BSD-3-Clause | SVG or canvas, on choice | two layers, without labels | no, to write in Vega | 293 KB |
| [ApexCharts](https://apexcharts.com/) 8.10.1 | conditions, below | SVG | no | no, below | 305 KB |

All draw lines, bars, stacked bars, pie, histogram and scatter plot. The sizes count the eight kinds (`docs/reference/PERFORMANCES.md`, chapter 26).

Set aside before the trial: [Observable Plot](https://observablehq.com/plot/) (no pie), Billboard.js (60,000 downloads a week, nothing the others lack), the modules of [D3](https://d3js.org/) (axes, legends and tooltips to write).

### Light and dark

Test: the colors are given as the CSS variables of the theme (`var(--color-line)`), then the mode is switched without telling the library.

| Result | Libraries |
|---|---|
| Follows alone, nothing redrawn | ECharts (in SVG), Unovis, Vega-Lite (in SVG), ApexCharts |
| Follows in part: the series, but its background and axes need its own `theme` option | Carbon Charts |
| Does not read a CSS variable: colors to resolve, chart to redraw at each switch | Chart.js, G2, Plotly |

A canvas has no access to the variables of the page: this limit comes with the technique.

One trap with ECharts: at the hover it computes a lighter color, which it cannot do from a variable, and the mark vanished. Settings that avoid it, checked on the eight kinds: `emphasis.itemStyle.color` and `emphasis.lineStyle.color` at `'inherit'`, and `emphasis.disabled` for the lines. They are to be set in one place, for every chart.

### Volume

Time to draw, in milliseconds (chapter 26 of `docs/reference/PERFORMANCES.md`).

| Library | 10,000 points | line of 100,000 | line of 1 million |
|---|---|---|---|
| Chart.js | 63 | 20 | 44 |
| Plotly, SVG | 378 | 90 | 356 |
| ECharts, canvas | 76 | 85 | 695 |
| ECharts, SVG | 261 | 107 | 861 |
| Plotly, WebGL | 219 | 404 | 1,102 |
| G2 | 1,770 | 330 | 1,413 |
| ApexCharts | 369 | 137 | 1,775 |
| Unovis | 388 | 409 | 3,955 |
| Vega-Lite, canvas | 117 | 242 | 5,000 |
| Carbon Charts | 811 | 779 | 6,494 |

With the reduction of section 3 made before the library, the million points never reach it: the scatter plot, which cannot be reduced so, matters most.

### Interface for the developer

Judgement of the trial, on the code written for the eight charts.

| Library | Use | Data | Adaptability |
|---|---|---|---|
| ECharts | one object of options, the same words from one kind to the other; long, but found quickly | values in arrays, or one table (`dataset`) shared by the series; typed arrays accepted | very high: each part has its style, `custom` series to draw one's own |
| Unovis | components to assemble; bounds and graduations of the axes, tooltips to write | rows as they are, read by functions | high by CSS; labels of the Sankey hard to place in a narrow frame |
| Plotly | one object of options, uneven names from one kind to the other | one array per column, close to the store of Prisme | medium: a look of its own, hard to erase |
| AntV G2 | a grammar, concise once learnt; long names (`labelFillOpacity`), faint defaults, removes its container when destroyed | rows as they are, transforms included | very high |
| Chart.js | the simplest for the usual kinds | one array per series | medium: no labels on the slices without a plugin, colors of the Sankey nodes taken from the flows |
| Carbon Charts | the shortest code | rows as they are, with imposed names (`group`, `value`) | low: the look of IBM |
| Vega-Lite | a grammar in JSON, very regular; its errors are quiet (an empty chart) | rows as they are, aggregates and classes included | high, limited to its grammar |
| ApexCharts | one object of options, simple | one array per series | medium |

### Extensibility

Read in the packages on 2026-12-25: what adds a kind of chart the library lacks.

| Library | Kinds beyond the eight | A kind of our own |
|---|---|---|
| ECharts | treemap, heatmap, box plot, candlestick, radar, funnel, gauge, graph, chord, map, calendar... | a function that returns shapes (`custom` series), which `registerCustomSeries` names as a kind |
| Unovis | area, treemap, heatmap, chord, graph, timeline, map... | a class over `XYComponentCore`, in D3 |
| AntV G2 | treemap, box plot, chord, graph, word cloud, gauge... | `register` a mark, a shape or a transform; marks also combine |
| Vega-Lite | what its marks and layers combine | layers, else the lower language, Vega, whose transforms and scales are open |
| Chart.js | radar, bubble, polar area; plugins for treemap, matrix... | a class over `DatasetController`, drawn in the canvas; plugins |
| Plotly | the widest set: scientific, financial, 3D, maps | shapes and annotations; a new kind means building the library again |
| ApexCharts | area, treemap, heatmap, box plot, candlestick, radar... | plugins (`registerPlugin`) and chart types (`use`), of recent versions; some kinds are paid |
| Carbon Charts | treemap, heatmap, radar, gauge, word cloud, map... | nothing documented in its types but classes to inherit |

Tried with ECharts: a waterfall chart, which it does not have, took one function of three lines, with its axes and the CSS variables of the theme working as for the other kinds.

Components for Vue: [`vue-echarts`](https://github.com/ecomfe/vue-echarts) 8.4.0, `@unovis/vue` 1.9.0, `vue-chartjs` 5.3.7, `@carbon/charts-vue` 1.11.0, `vue3-apexcharts` 1.11.3; that of Plotly has not moved since 2022.

### Printing

SVG stays sharp at any size in a PDF; a canvas enters it as an image. A chart drawn for the screen was cut at the right edge of a narrower page: a report draws its charts at the width of the paper before printing.

### Licenses of Apex

Read on 2026-12-25 in the `LICENSE.md` of the packages.

- [ApexCharts](https://apexcharts.com/license) 8.10.1: a free project under an OSI license, distributed free of charge, without a paid edition, and kept by an individual, may include and redistribute it, and let its users build charts. Prisme, under MIT, answers these conditions as it is. Two consequences: the right ends if a paid edition appears, and a user of Prisme whose organization reaches 2 million dollars of yearly resources needs a paid license of their own.
- ApexSankey 1.16.2, the Sankey of the same publisher: a paid license for everyone, free projects included. ApexCharts itself has no Sankey.

### Proposal

**ECharts, in SVG**: the eight kinds, the theme followed alone, sharp in print, the best volume among those that follow the theme, an adaptable rendering, and a short way to add a kind of our own, the only one tried. Its canvas stays available for a very large scatter plot, at the price of a redraw at the switch of theme. Unovis is second: lighter, but with more code of our own.

## 5. Open questions

1. The library: ECharts, as proposed?
2. Place of a chart. Two tracks to try: another view of the result, in place of the grid, or a cell of a notebook whose only role is the chart. That cell reads the result of a SQL cell whose grid may stay hidden, so that a report shows the chart alone **[decided]**. A panel beside the Pivoteur is set aside.
3. Number of slices of a pie, and of classes of a histogram, by default.
