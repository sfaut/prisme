# Abscisse, the charting library

This document gathers the ideas for the charting library of Prisme: its name, its stack, its contracts and its rendering. The reasons to write one are in `docs/ideas/CHARTS.md`, the computations of the Pivoteur in `docs/roadmaps/PIVOTER.md`, section 7. Its base is written in `packages/abscisse/` since 2026-12-27, whose names are used here (`docs/ideas/ABSCISSE-NAMES.md`): the work, its decisions and its steps are in `docs/roadmaps/ABSCISSE.md`, which prevails over this document. Settled points are marked **[decided]**, the others are proposals.

## 1. Aims

- A library that knows nothing of Prisme, nor of the Pivoteur, and can be published on its own **[decided]**.
- The figures come from a source that the application gives; the Pivoteur is one among others **[decided]**.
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

1. **Query**: the settings of the chart become a question to its source.
2. **Table**: the source answers with columns.
3. **Layout**: a pure function turns the table, the options and a size into a list of shapes, labels placed. No browser needed, hence tests on exact positions.
4. **Drawing**: the shapes become SVG, in the page or as a text (export, print at the width of the paper).

## 4. Contracts

Written before the library, they now live with it: the types in `packages/abscisse/src/contracts/`, their use in `packages/abscisse/README.md`, their names in `docs/ideas/ABSCISSE-NAMES.md`. What was decided of them:

- A chart is made of three things: **what** to draw (`spec`), **where** the figures come from (`data`), **how** to draw it (`options`). `spec` and `options` are plain JSON, which can be saved, sent and written by hand.
- `data` is rows, columns, or a source with a `read` **[decided]**. Rows and columns are told apart by the container, a list or an object, without a look at the values **[decided]**.
- `compute`, in the `spec`, tells whether the figures are computed **[decided]**. Without it, the values are drawn as they are, one per point; several for one point are an error. Two sources, one per case, were tried in the mock-up: the choice said a second time what `compute` says already.
- `period` belongs to the dates alone **[decided]**: a period, from the century to the microsecond, or an interval such as `{ every: 10, unit: 'minute' }`. `part` takes the same part of every date.
- Every source ends with the same table, in columns **[decided]**. It tells the groups without data (`empty`) and what it left out (`notes`), which the chart shows rather than dropping rows in silence.
- The library never computes an aggregate that its source does not announce (`capabilities`): it refuses it by name, never with another figure in its place.
- An error names the setting, the value given and what was expected.

## 5. Rendering

An interactive mock-up draws the kinds below and shows the code of each setting: [second section of the board](https://claude.ai/artifact/121D8ErMvPZnMYL2VAoRKY#abscisse), private to the maintainer. It is a prototype in plain JavaScript that follows section 4; run again as shown, its code gives the same drawing (2026-12-25).

### Exact shapes

A rounded shape blurs where a value ends **[decided]**. Bars have corners of 1 pixel, which can be set to 0; lines go straight from one value to the next. A smoothed line stays an option, off by default, as it shows values that do not exist between the points. The shares of a tooltip carry one decimal, so that they add up to 100% to a tenth or so.

### Static or responsive

Two settings, set apart: `size` follows the container, or keeps a width and a height; `interactive` at `false` gives a plain drawing, without tooltip, guide, keyboard nor click, for a report or an export. `toSvg` gives the same as a text.

### Tooltip and guides

- Tooltip, optional **[decided]**: `trigger` (what opens it: the pointer anywhere over the figures, a mark alone, nothing), `place` (where it stands: near the pointer, beside the mark, over it), `values` (every series at that X, or the one pointed), `sort`, `total`, `shares`, `swatch` (color of the series), `background` (dark as the tooltips of Prisme, by default, or that of the page), `opacity` (85% by default **[decided]**).
- Guides that follow the pointer: on X a line, dashed or not, or a band; on Y a line. Each can carry its value on the axis (`label`).
- Defaults **[decided]**: a vertical line on lines, a band on bars.
- **References**, another thing: fixed lines at a value or a date, with a label (target, threshold).
- The tooltip never leaves the window and never lies under the pointer. The arrows of the keyboard move it from one X to the next, or from one series to another; Home, End, Page Up and Page Down go further, Enter picks as a click does, Escape leaves.
- For a screen reader, the drawing is a slider along X: its name says what is drawn, its value the figures of the X read.
- The scale of the figures makes room for the fixed lines, unless its bounds are given: a line beyond them is told under the chart.
- A legend takes 30% of the drawing at most, and counts the names left out; the tooltip tells 24 series at most, the one pointed included.

### Room of the labels

The labels of an axis are measured, and the drawing takes the room left. When they do not fit, `labels.overflow` chooses: one in two and so on (default for dates and numbers), turned, on several lines, or cut with the whole text in the tooltip (default for categories). `maxLength` bounds the room they take.

### Labels of the values

None by default; all, the last of each line, or the lowest, set under its point, and the highest. A label that would cover another is left out. In a bar too short, it goes outside. Its color is that of the text, light or dark after its background.

### Points without a value

`line.missing` chooses, for lines and areas **[decided]**: line cut, down to 0, joined to the next point, or joined by a dashed line.

### Histogram

- A bin holds its lower bound and leaves its upper one to the next bin: 10 falls into 10 – 20. With a highest value given, the last bin holds it, and ends there even if it is narrower.
- The bars touch, a pixel apart. The bounds are written under their edges, one in two, in five or in ten when there is no room for all; those given always are.
- The rows beyond the bounds, and those without a number, are counted under the chart.
- Dates by `period` make a histogram too, whose bars touch.

### Pie and donut

- Slices go clockwise from the top. A value of zero has no slice; a negative one is refused by a message.
- One ring per level. A slice of the first level has a color of its own, its children the same color more and more transparent, which works in light and in dark.
- A click on a slice made of others zooms in on it, a click at the center goes back. The keyboard does the same: left and right go around a ring, down goes outward, up goes inward, Enter opens or goes back.
- The labels outside stand in two columns, 16 pixels apart at least, each as near as it can be to its slice. For want of room, the pie shrinks down to half its size, then a label loses its share, then the end of its name; without the height for all, those of the smallest slices are left to the tooltip.
- A label inside is written flat, along the ring or along the radius, whichever its slice can hold first.
- The tooltip tells the figure, then its shares of its parent, of the circle and of the total.

### Rankings

Three charts answer three questions **[decided]**; the first and the last are in the mock-up of the study.

- **Who is first**: horizontal bars, the greatest first (`kind: 'bar', direction: 'horizontal', sort: 'value'`). Long labels have the room they need.
- **Who is on the podium**: a ranking without a period (`kind: 'ranking'`, no `x`): three steps, then the rest below, without bars.
- **Who overtakes whom**: one line per series, its rank at each period, 1 at the top (`kind: 'ranking'`), known as a bump chart. The library ranks the values it receives, equal values at the same rank; the tooltip recalls the value beside the rank, as a rank hides the gap between two series.

The drawing of the last follows [this ranking of languages](https://www.developpez.net/forums/attachments/p625907d1/a/a/a) **[decided]**: the periods at the top, the rank in a disc, the names at both ends, a line flat near each disc. With `ranking.maxRanks`, a series that leaves the first ranks ends in a short line, and one that comes back is joined by a dotted line passing below. The turn between two discs is a drawing, as is a straight line: no rank exists between two periods.

Equal series stand one under the other, with the same rank in their discs, in the order of the period before. Under the pointer, the line of a series passes over the others, which become lighter (`ranking.faded`). A podium counts the series it has no room for, and becomes three lines put forward in a frame narrower than 400 pixels.

A slope chart, which joins two dates by a straight line per series, is the kind `line` with two values on X; it keeps the gaps that ranks hide.

### Sankey

`kind: 'sankey'` reads the source in `x`, the target in `series` and the value in `y`. Two settings asked for: the gap between the flows of a node (`sankey.gap`) and their elbow (`sankey.bend`). No library of the board has both, read in their packages on 2026-12-25:

| Library | Gap between flows | Elbow |
|---|---|---|
| [ECharts](https://echarts.apache.org/en/option.html#series-sankey.lineStyle.curveness) 6.1.0 | no; between nodes, `nodeGap` | `lineStyle.curveness` |
| ApexSankey 1.16.2 (paid) | `edgeGap` | no |
| Unovis, G2, Carbon Charts, Plotly, Chart.js | no; between nodes | no |

The elbow asked for is that of [this notebook](https://observablehq.com/@eesur/where-does-ai-take-a-banks-workforce) **[decided]**, over `d3-sankey` with a drawing of its own: the flow goes straight, turns in the middle, then goes straight again. Drawn as one thick stroke along its middle line, it keeps its thickness in the turn; two edges drawn apart come closer there, and choke it. `sankey.bend` is the share of the way taken by the turn. A turn too tight for a thick flow is widened as far as the room allows, or its inner edge would fold.

Two more traits come from it: the widest flows are drawn first, so that the thin ones pass over them, and each has a thin edge in the color of the background (`sankey.border`), so that a crossing reads as one over the other. At 0, the flows show through each other.

The names stand beside the nodes, at their left in the last column; `valueLabels.show` adds the figures. A name without room is cut, then left to the tooltip. The keyboard goes along a column with up and down, and follows the flows with left and right. A loop is refused by a message that names it, `Paris → Lyon → Paris`.

The thickness of a flow always follows its value. The gap lengthens the node, whose height then stands for its value plus the gaps: 0 by default, so that heights stay exact.

### Radar

`kind: 'radar'` puts one spoke per value of X, from the top and clockwise, and draws one outline per series. The figures go from the center outwards on the axis of the other kinds (`options.axes.y`): it starts at 0, unless a bound or a logarithmic scale says otherwise.

- Fewer than three spokes are refused by a message: there is no shape to compare.
- Where a figure is missing, `radar.missing` decides, as for the lines. An outline that is cut is not filled.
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
- `zones` cut the scale: the arc takes the color of the one that holds its figure, and the tooltip its name. `targets` are the values to reach, marked across the rings.
- `sweep` opens the dial from a quarter to the whole circle. Between 180 and 270 degrees, the names of several rings stand in the part left empty; otherwise the legend has them.
- With rounded ends (`rounded`), the figure is at the middle of the round, as are the bounds.

The rings nearer to the center are shorter for the same figure: angles compare, lengths do not. Horizontal bars compare better, and stay the proposal of a reader in doubt.

### Units, waffle

`kind: 'unit'` draws one mark per unit, or per round number of them, told under the chart (`1 mark = 50`). The marks of a value have its color. Three choices are independent:

- **What the marks count** (`by`): the values, or the shares of a whole. Shares take 100 marks (`marks`), given by the greatest remainders, so that their number is exact; a part with a value keeps one mark at least. `whole` gives the whole that the parts are taken from, the rest being gray.
- **How they stand** (`layout`): in a grid, as seats around a circle or in a half circle, in one group or one column per value, or inside an outline: a funnel, ten outlines of the library, or the path of an SVG.
- **What they are** (`shape`): a circle, a square, one of the same ten outlines, the path of an SVG, or an image. An image is given by its address, or by a file written in a `data:` address; it is filled with the color of its part unless `tinted` is false, so that the parts are still told apart. Only images of the page, of the web (`http`, `https`) or `data:image/` are accepted. A browser runs no script in an image shown this way. An export of the chart keeps the address: a program that opens it without the network shows only the images written in it.

Every arrangement has its settings, each one chosen after the room and the marks when it is left alone:

| Arrangement | Settings |
|---|---|
| Seats, `circle` and `half-circle` | `sweep`, `hole`, `rows`, `rotation`, `fill` |
| `grid` | `marksPerRow`, `fill` |
| `groups` | `partsPerRow`, `names` |
| `columns` | `marksPerRow`, `partsPerRow`, `names` |
| `funnel` | `neckWidth`, `neckHeight`, `rotation`, `fill` |
| Outlines | `rotation`, `fill`, or a path of one's own |

`gap` sets the room between the marks in all of them.

The **waffle** is `layout: 'grid'`, `shape: 'square'`, `by: 'share'`. With a series, each value of X has its own drawing, all with the same value of a mark: dates on X give one waffle per period.

The outlines were drawn for Abscisse. The unit chart and the waffle of ApexCharts are paid kinds, outside its free license: their behaviours were read in their documents, neither their code nor their drawings.

A negative figure is refused, and more than 5,000 marks too.

### Heatmap

`kind: 'heatmap'` puts a column per value of X, a row per series, and tells the figure of each cell by its color.

- The color goes from light to full as an opacity over the background, so that light and dark pages each have their own light end. With figures on both sides of `midpoint` (0), a second color, the farthest in the palette, takes those under it; both sides are on one scale, so that two equal gaps have the same strength.
- `shades` cuts the scale into a few colors, `min` and `max` bound it. The strip of the legend writes its bounds, and shows the figure under the pointer.
- A cell without data is gray, and the legend says so: it is neither 0 nor the lowest figure.
- `shape`: squares, or cells stretched over the room with `stretched`; hexagons are regular and shifted by half a cell; circles and diamonds.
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
| Histogram | one column of numbers or dates, number of bins | counts the rows of each bin |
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

A bar chart shows a value per category, already in the result; a histogram counts the rows by bin of values.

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
- Abscisse knows no country: the outlines come from a source, as the figures do. The French maps can then be published apart.

### Open question

- Levels of precision of the maps fetched on demand: how many, and their sizes, to measure.

## 9. In public

The roadmap is `docs/roadmaps/ABSCISSE-OPENING.md`, whose decisions prevail. What was said of it before:

- **Repository** `sfaut/abscisse`, created by the maintainer, whose root is `packages/abscisse/` with its history.
- **npm**, free for a public package. The maintainer creates an account protected by two factors and makes the first publication; the CI makes the next ones, on a tag and with their agreement. `abscisse` was free on 2026-12-26; npm may refuse it, as it asks for [names that do not resemble others](https://docs.npmjs.com/package-name-guidelines) and `abscissa` is in its registry. Fallback: `@sfaut/abscisse`.
- **Two forms**: modules, and a single file, D3 included, for a page without a build. Versions of its own, `v0.x` then `v1.0.0`.
- **Site** on GitHub Pages, `sfaut.github.io/abscisse`, in English, in a modern technical style, among three proposals:
    - presentation, with real charts to handle;
    - documentation: start, one page per kind, sources, wrappers, options drawn from the types;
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
