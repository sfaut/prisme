# Charts

This document gathers the ideas for drawing a result as a chart, in a cell of a notebook (`docs/ideas/NOTEBOOK.md`) and in an editor, and the questions still open. Nothing is implemented. Settled points are marked **[decided]**, the others are proposals.

## 1. Kinds

Four kinds first **[decided]**: lines, pie, bars, histogram. The others of the table are compared too, as they weigh in the choice of the library; the Sankey is a strong plus.

| Kind | Settings | Drawing |
|---|---|---|
| Lines | X (date or number), one or several Y, a column of series | none; reduced when the points outnumber the pixels (section 3) |
| Lines with areas | as lines | the area under each line, light enough to see those behind |
| Stacked lines | X, one or several Y, a column of series | the areas add up; in values, or in % of the total of each X (shares) |
| Ranking | category, value; or a date too | horizontal bars, the greatest first; or the rank of each series at each date |
| Bars | X (category), one or several Y, a column of series, side by side, stacked, or stacked in % (shares) | none |
| Pie | label, value | the smallest slices gathered as "Autres" past a number of slices |
| Histogram | one column of numbers or dates, number of classes | counts the rows of each class |
| Pie with levels | labels from the center outwards, value | one ring per level, each part under its parent |
| Heatmap | X and Y (categories), value | one cell per pair, its color darker as the value grows |
| Box plot | category, one column of numbers | median, quartiles, extent and outliers of each category |
| Violin plot | category, one column of numbers | the density of the values of each category: it shows two humps where a box plot hides them |
| Scatter plot | X, Y (numbers), a column of series | one point per row |
| Sankey | source, target, value: one row per flow | the width of each flow follows its value; gap and elbow of the flows are settings |
| Map | code of an area, or coordinates; value | the area colored by its value (section 7) |

A bar chart shows a value per category, already in the result; a histogram counts the rows by class of values.

## 2. Computations

Two uses **[decided]**:

- **The SQL gives an aggregate**: the chart draws its rows as they are.
- **The SQL gives raw rows**: the chart groups them and computes, as the Pivoteur does, to see them at once.

The engine of the Pivoteur (`crates/pivot`) computes for both, and the library only draws **[decided]**. It already groups by the values of a column or by a precision of its dates, with `COUNT`, `SUM`, `AVG`, `MIN` and `MAX`. The settings of a chart gain an aggregate, "None" for the first use. A histogram asks one thing it lacks, classes of numbers: they are added to the Pivoteur itself **[decided]** (`docs/roadmaps/PIVOTER.md`), where the editors profit from them too. The figures of a chart and of a pivot table are then the same.

The bounds of the classes are settings: a lowest and a highest value, and the classes without a row shown at 0 or left out **[decided]**. The rows out of the bounds are counted and told, never dropped in silence **[decided]**.

What the engine lacks for the kinds of section 1:

| Computation | Kinds | State |
|---|---|---|
| Share of the total of a line or of a column | stacked in % | done (ticket #35, `docs/roadmaps/PIVOTER.md`) |
| Classes of numbers | histogram | planned |
| Median, quartiles, extent of the whiskers, outliers | box plot | to add, as measures (below) |
| Density | violin plot | to add with the violin plot |
| Periods without a row | lines, bars | to add (proposal, below) |

### Time series

Going from the day to the week, then to the month, belongs to the Pivoteur (proposal), and the axis of time to the library.

- The Pivoteur already has ten precisions, from the year to the microsecond, ISO weeks included (`crates/pivot/src/dates.rs`), set in the menu of a level.
- A change of period starts again from the rows. A week can straddle two months, so months do not come from weeks; an average of averages is wrong when the groups differ in size.
- Among the libraries, [Vega-Lite](https://vega.github.io/vega-lite/docs/timeunit.html) groups by period (`timeUnit`), and [Plotly](https://plotly.com/javascript/reference/histogram/#histogram-xbins-size) does in its histograms (`"M1"` for a month). A period computed there could differ from that of the pivot table beside it.
- Missing: the periods without a row. A line that joins January to March hides that February is empty. Each side takes its part **[decided]**. In the Pivoteur, a setting of the level, "Afficher les périodes sans valeur", adds them with a value to choose: nothing (NULL) or a number; by default 0 for `COUNT` and `SUM`, NULL for `AVG`, `MIN` and `MAX`, as an average of 0 reads as a real figure. In the chart, a setting chooses the drawing: line cut, down to 0, joined to the next point, or joined by a dashed line. The engine tells the chart which periods it added, so that this choice works whatever value the table shows. A text such as "Fermé" is set aside **[decided]**: it would say the same of every missing period, whatever its cause, and put words in a column of numbers.
- Left to the library: the position of a date on the axis in proportion to time, and labels that thin out with the width (years, months, days).

### Box plot

The whiskers stop at the last value within 1.5 times the distance between the quartiles, the rule of [Vega-Lite](https://vega.github.io/vega-lite/docs/boxplot.html) by default; the values beyond are the outliers, drawn as points.

All are measures of the Pivoteur **[decided]**, one column each, as `SUM` and `AVG` are. On the amounts of the board:

| Pays | Q1 | Médiane | Q3 | Moustache basse | Moustache haute | Extrêmes min | Extrêmes max |
|---|---|---|---|---|---|---|---|
| France | 67 | 82 | 99.25 | 20 | 147 | | |
| Belgique | 60 | 108 | 146 | 30 | 174 | | |
| Allemagne | 90.75 | 115 | 143.25 | 15 | 201 | 10 | |

- Median and quartiles are one computation, `PERCENTILE_CONT` of the SQL standard, at 0.5, 0.25 and 0.75; the menu names these three, and takes any other share.
- The outliers make two measures, those below the box and those above. Each is a list, shown as a `GROUP_CONCAT` is: values separated by a comma, cut at the longest text with the number left out. The chart receives them as numbers, and draws the furthest ones, telling how many it leaves out.
- None of them adds up: a total reads its rows again, as `COUNT(DISTINCT)` does (`crates/pivot/src/measures.rs`).

## 3. Large results

A notebook has no row limit. A line of 1 million points is reduced to what the screen can show, keeping the lowest and the highest value of each step, so that no peak disappears; the chart says that it is reduced. Bars and pies of too many categories say so, rather than draw an unreadable picture.

## 4. Native support and new kinds

Eight libraries and a trial of our own drew the same fifteen charts, with the same data and colors, on 2026-12-25: [board of the charts](https://claude.ai/artifact/121D8ErMvPZnMYL2VAoRKY), private to the maintainer. Each was given the same care: its defaults first, then the settings needed to reach the same look.

### What each library draws

**Yes**: a kind or an option of the library. **Plugin**: a package apart. **Assembled**: obtained by laying simpler charts over each other. **Written**: a drawing function of ours. **No**: not drawn.

| Kind | ECharts | Unovis | Plotly | G2 | Chart.js | Carbon | Vega-Lite | ApexCharts |
|---|---|---|---|---|---|---|---|---|
| Lines, areas, bars, pie, histogram, scatter plot | yes | yes | yes | yes | yes | yes | yes | yes |
| Stacked lines and bars | yes | yes | yes | yes | yes | yes | yes | yes |
| Pie with levels | yes | yes | yes | assembled | assembled, without labels | no | assembled, without labels | yes |
| Heatmap | yes | yes | yes | yes | plugin | yes | yes | yes |
| Box plot | yes | yes | yes | yes | plugin | yes | yes | yes |
| Violin plot | written; plugin exists | no | yes | yes, faulty | plugin | no | assembled | yes |
| Sankey | yes | yes | yes | yes | plugin | yes | no | paid product apart |

The trial of our own draws the fifteen (section 6).

- Violin of G2: the shapes stay narrow and run below the axis; not settled during the trial.
- Violin of ECharts: drawn by a function of ours. Its publisher offers [`@echarts-x/custom-violin`](https://github.com/apache/echarts-custom-series) 1.1.1, not tried.
- Plugins of Chart.js: [chartjs-chart-matrix](https://github.com/kurkle/chartjs-chart-matrix) 3.1.1, [`@sgratzl/chartjs-chart-boxplot`](https://github.com/sgratzl/chartjs-chart-boxplot) 4.4.5, [chartjs-chart-sankey](https://github.com/kurkle/chartjs-chart-sankey) 0.25.2: three publishers to follow besides Chart.js.
- ApexCharts loads its violin and its pie with levels apart (`apexcharts/violin`, `apexcharts/sunburst`).

What the library computes, when it is given the raw values:

| Computation | Done by the library | Given by us in the trial |
|---|---|---|
| Shares in % | Plotly, G2, Vega-Lite, Carbon, ApexCharts (bars) | ECharts, Unovis, Chart.js |
| Median and quartiles | Plotly, G2, Vega-Lite, Carbon, Chart.js (plugin) | ECharts, Unovis, ApexCharts |
| Density | Plotly, G2, Vega-Lite, Chart.js (plugin) | ECharts, ApexCharts |

As the engine of the Pivoteur computes (section 2), this second table weighs little: a library that takes the figures as given suits Prisme better than one that computes its own.

### Creating a kind

Read in the packages on 2026-12-25: what adds a kind of chart the library lacks.

| Library | Kinds beyond the fifteen | A kind of our own |
|---|---|---|
| ECharts | treemap, candlestick, radar, funnel, gauge, graph, chord, map, calendar... | a function that returns shapes (`custom` series), which `registerCustomSeries` names as a kind |
| Unovis | treemap, chord, graph, timeline, map... | a class over `XYComponentCore`, in D3 |
| AntV G2 | treemap, chord, graph, word cloud, gauge... | `register` a mark, a shape or a transform; marks also combine |
| Vega-Lite | what its marks and layers combine | layers, else the lower language, Vega, whose transforms and scales are open |
| Chart.js | radar, bubble, polar area; plugins for treemap... | a class over `DatasetController`, drawn in the canvas; plugins |
| Plotly | the widest set: scientific, financial, 3D, maps | shapes and annotations; a new kind means building the library again |
| ApexCharts | treemap, icicle, waterfall, candlestick, radar... | plugins (`registerPlugin`) and chart types (`use`), of recent versions; some kinds are paid |
| Carbon Charts | treemap, radar, gauge, word cloud, map... | nothing documented in its types but classes to inherit |

Tried with ECharts only: a waterfall chart and a violin plot, which its core does not have. Each took one short function, with the axes and the CSS variables of the theme working as for the other kinds.

Components for Vue: [`vue-echarts`](https://github.com/ecomfe/vue-echarts) 8.4.0, `@unovis/vue` 1.9.0, `vue-chartjs` 5.3.7, `@carbon/charts-vue` 1.11.0, `vue3-apexcharts` 1.11.3; that of Plotly has not moved since 2022.

## 5. Library

### Technique, license, size

| Library | License | Technique | Size, gzip |
|---|---|---|---|
| [ECharts](https://echarts.apache.org/) 6.1.0 | Apache-2.0 | SVG or canvas, on choice | 233 KB |
| [Unovis](https://unovis.dev/) 1.9.0 | Apache-2.0 | SVG | 101 KB |
| [Plotly](https://plotly.com/javascript/) 4.4.0 | MIT | SVG, WebGL for some kinds | 1,437 KB |
| [AntV G2](https://g2.antv.antgroup.com/) 5.4.9 | MIT | canvas | 429 KB |
| [Chart.js](https://www.chartjs.org/) 4.6.4, with its plugins | MIT | canvas | 91 KB |
| [Carbon Charts](https://charts.carbondesignsystem.com/) 1.27.28 | Apache-2.0 | SVG | 161 KB |
| [Vega-Lite](https://vega.github.io/vega-lite/) 6.5.0 | BSD-3-Clause | SVG or canvas, on choice | 294 KB |
| [ApexCharts](https://apexcharts.com/) 8.10.1 | conditions, below | SVG, canvas as a module | 321 KB |
| Trial of our own, on modules of [D3](https://d3js.org/) | ISC, BSD-3-Clause (`d3-sankey`) | SVG | 25 KB |

The sizes count the kinds that each one draws (`docs/reference/PERFORMANCES.md`, chapter 26).

Set aside before the trial: [Observable Plot](https://observablehq.com/plot/) (no pie), Billboard.js (60,000 downloads a week, nothing the others lack).

### Light and dark

Test: the colors are given as the CSS variables of the theme (`var(--color-line)`), then the mode is switched without telling the library.

| Result | Libraries |
|---|---|
| Follows alone, nothing redrawn | ECharts (in SVG), Unovis, Vega-Lite (in SVG), ApexCharts |
| Follows in part: the series, but its background and axes need its own `theme` option | Carbon Charts |
| Does not read a CSS variable: colors to resolve, chart to redraw at each switch | Chart.js, G2, Plotly |

A canvas has no access to the variables of the page: this limit comes with the technique.

One trap with ECharts: at the hover it computes a lighter color, which it cannot do from a variable, and the mark vanished. Settings that avoid it, checked on the fifteen kinds: `emphasis.itemStyle.color` and `emphasis.lineStyle.color` at `'inherit'`, and `emphasis.disabled` for the lines. They are to be set in one place, for every chart.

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

### Popularity and upkeep

Read on GitHub and npm on 2026-12-25. The issues and pull requests are those opened in the last twelve months, and what became of them.

| Library | Stars | Downloads a week | Issues: opened, closed | Pull requests: opened, merged, still open | Stable releases | All issues open |
|---|---|---|---|---|---|---|
| ECharts | 68,000 | 12.1 M | 191, 58 | 403, 70, 291 | 1 | 1,211 |
| Chart.js | 67,900 | 17.4 M | 57, 40 | 475, 260, 126 | 5 | 425 |
| Plotly | 18,400 | 0.96 M | 236, 131 | 349, 213, 46 | 13 | 738 |
| ApexCharts | 15,200 | 2.8 M | 93, 92 | 224, 180, 9 | 40 | 248 |
| G2 | 12,700 | 0.52 M | 35, 22 | 100, 80, 8 | 2 | 168 |
| Vega-Lite | 5,600 | 2.7 M | 29, 8 | 254, 117, 102 | 3 | 719 |
| Unovis | 2,900 | 0.49 M | 45, 25 | 279, 235, 14 | 9 | 82 |
| Carbon Charts | 1,100 | 0.15 M | 63, 39 | 50, 29, 20 | 28 | 274 |

ECharts is among the most used and the slowest to answer: 30% of the year's issues closed, one stable release, and 98 of its last 100 pull requests waiting, all opened in ten days. It is still worked on, with 97 commits since June. ApexCharts and Unovis answer best; Unovis is little used.

### Interface for the developer

Judgement of the trial, on the code written for the first eight charts.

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

### Printing

SVG stays sharp at any size in a PDF; a canvas enters it as an image. A chart drawn for the screen was cut at the right edge of a narrower page: a report draws its charts at the width of the paper before printing.

### Licenses of Apex

Read on 2026-12-25 in the `LICENSE.md` of the packages.

- [ApexCharts](https://apexcharts.com/license) 8.10.1: a free project under an OSI license, distributed free of charge, without a paid edition, and kept by an individual, may include and redistribute it, and let its users build charts. Prisme, under MIT, answers these conditions as it is. Two consequences: the right ends if a paid edition appears, and a user of Prisme whose organization reaches 2 million dollars of yearly resources needs a paid license of their own.
- ApexSankey 1.16.2, the Sankey of the same publisher: a paid license for everyone, free projects included. ApexCharts itself has no Sankey.

### Summary

A library of our own is chosen (section 6; its contracts in `docs/ideas/CHART-LIBRARY.md`). **ECharts, in SVG**, was the best of the eight for Prisme: every kind but the violin plot, the theme followed alone, sharp in print, a good volume among those that follow the theme, and a short way to add a kind. Its weak point is its upkeep: a bug met there may have to be worked around for long. Unovis is second: lighter and better kept, but with more code of ours, and no violin plot.

## 6. A library of our own

Asked: what would it cost, bring, and is it feasible? A trial answers, the ninth column of the board.

### Feasibility

The fifteen kinds were drawn in 49 dense lines (8 KB of source), over four modules of D3 that hold the hard computations: `d3-scale` 4.0.3 (scales, round graduations), `d3-shape` 3.2.1 (lines, areas, slices, stacks), `d3-sankey` 0.12.3 (place of the nodes and flows), `d3-array` 3.2.5. It has axes, tooltips and the theme, weighs 25 KB instead of 233, and draws 10,000 points in 51 to 132 ms where ECharts in SVG takes 429 to 488 in the same series (chapter 26). The million points of a line are reduced before the drawing, in 28 to 69 ms.

That trial is a sketch. It does not have: an axis of time, negative values, labels that avoid each other, tooltips with every series of a stack, use by keyboard and by screen reader, zoom, transitions, tests. `d3-sankey` has not moved since 2022.

### Cost

Drawing is the small part; the edge cases are the cost: labels that collide, tiny slices, empty or NULL values, very long names, narrow frames. For scale, the components of Unovis are 18,500 lines and Chart.js 14,900, for more kinds and every user's case. Estimate for the needs of Prisme, not measured: 2,000 to 3,000 lines with their tests for the four first kinds and the stacked ones, then 100 to 300 per kind. Its upkeep is ours for good, where a library brings its fixes and its new kinds.

### Gain

- **Pivoteur**: a chart and a pivot table are two views of one result of the engine: same levels, measures, formats of numbers and dates. A click on a bar can filter, or open the next level, as in the table. A library allows it too, through its events and a layer that translates the data and the selection both ways; ours would read the result as it is.
- **Theme**: marks take the classes and the roles of `web/src/assets/main.css` (rule 10 of `CLAUDE.md`), with nothing to translate. The trap of the hover met with ECharts cannot occur.
- **Vue**: marks are elements of a template, with the tooltips, menus and focus of the interface (Reka UI).
- **Languages**: the texts and the numbers go through those of Prisme.
- **Printing**: the same component draws at the width of the paper.
- **Weight**: a tenth of ECharts.

What it does not bring: a richer set of kinds. Graphs and 3D stay out of reach at a reasonable cost. Maps are planned over `d3-geo` (section 7).

The kinds seen in the other libraries will join over time **[decided]**. First noted: the [unit chart](https://apexcharts.com/docs/chart-types/unit-chart/) of ApexCharts, one mark per unit of value, as a grid (waffle) or as pictograms. It is a paid kind there, outside the free license.

### Decision

A library of our own, over the modules of D3 **[decided]**, for its speed and the full control of the rendering. The engine already computes everything, which leaves the drawing alone, for a short list of kinds. The risk is the time spent on the edge cases: lines and bars come first, in real use, before the other kinds.

What Prisme saves of a chart is its settings, in its own words: kind, source, levels, measures, options. The drawing is made again from them at each display.

## 7. Maps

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

## 8. Open questions

1. Place of a chart. Two tracks to try: another view of the result, in place of the grid, or a cell of a notebook whose only role is the chart. That cell reads the result of a SQL cell whose grid may stay hidden, so that a report shows the chart alone **[decided]**. A panel beside the Pivoteur is set aside.
2. Number of slices of a pie, and of classes of a histogram, by default.
3. Levels of precision of the maps fetched on demand: how many, and their sizes, to measure.
