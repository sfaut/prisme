# Names of Abscisse

Proposal validated on 2026-12-27 (`docs/roadmaps/ABSCISSE-OPENING.md`, step 1). Every public name and every default was read; the internal names follow the same rules. Applied on the same day, down to the charts saved by Prisme.

## Rules

1. **Global consistency first.** A notion has one name everywhere, a name stands for one notion, and names of the same role have the same form. It wins over the preference for a name taken alone.
2. **A kind is the word before "chart"**, in the singular: a line chart, a ranking chart. Its options, its files, its messages and its page bear that very name.
3. **Every kind has its own options**, and reads those of no other kind. What several kinds share (axes, legend, tooltip, colors) stands at the first level.
4. **`'auto'`** when the library decides, **`'all'`** when nothing is limited, **`'none'`** when nothing is shown. Never 0, `null` nor an empty text in their place.
5. **Limits** start with `max` or `min`; bounds of a scale are `min` and `max`; an interval goes `from`, `to`.
6. **A switch** is a noun when it shows a thing (`legend`, `ticks`), a participle when it changes a look (`rounded`, `stretched`).
7. **Lengths are in pixels, shares from 0 to 1, angles in degrees**, and the description says which.
8. **A value of several words** is written with hyphens, `'half-year'`; a key in camelCase.
9. **The usual word of charts** is taken when there is one, so that a developer or an AI finds it without reading: `sankey`, `bins`, `diverging`.

## Lexicon

| Word | Stands for |
|---|---|
| kind | Sort of chart |
| data | What is given to a chart: rows, columns or a source |
| source | Object that answers the questions of a chart, by `read` |
| dimension, measure | Column that groups, column that is a figure |
| series | What takes a color: one per value of a column, or per measure |
| period, interval, part | A month; five minutes; the month of any year |
| bin | Class of numbers |
| missing, empty | A point without a value; a group without a row |
| mark | What is drawn for a figure: point, bar, slice, cell, unit |
| shape | Outline of a mark |
| zone | Interval of a scale that has a color |
| label, name, title | Text written on the drawing; text that identifies a series or a value; heading |
| place | Where a thing stands around another |
| sort | Order of things |
| step | Stage of a funnel, and nothing else |

## Kinds

| Now | Proposed | Reason |
|---|---|---|
| `lines` | `line` | Rule 2; its options are already `line` |
| `bars` | `bar` | Same |
| `ranks` | `ranking` | Rule 2 |
| `flows` | `sankey` | Rule 9; Prisme and the messages say Sankey |
| `units` | `unit` | Rule 2 |
| `pie`, `histogram`, `radar`, `funnel`, `gauge`, `heatmap` | unchanged | |

`sankey` and `alluvial` are two kinds **[decided]**. A Sankey is given a source, a target and a value: its columns follow from the flows, one of which can skip a column or end early. An alluvial, to come after v0.1.0, is given one column per axis and a value, each axis being a variable, as [Data Viz Project](https://datavizproject.com/data-type/alluvial-diagram/) defines it. [D3](https://github.com/d3/d3-sankey) and [ECharts](https://echarts.apache.org/en/option.html#series-sankey) name `sankey` what Abscisse draws.

Options: `ranks`, `flows`, `units`, `heat` become `ranking`, `sankey`, `unit`, `heatmap`.

## What to draw (`spec`)

| Now | Proposed | Reason |
|---|---|---|
| `step: 'month'` | `period: 'month'` | "Step" is a stage of a funnel; the type is already `Period` |
| `Slice` (`{ every, unit, origin }`) | `Interval` | A slice is that of a pie |
| `'half'` (period) | `'half-year'` | `'half'` is also a half circle |
| `'monthday'`, `'weekday'` | `'day-of-month'`, `'day-of-week'` | Rule 8 |
| `order` (names of series) | `seriesOrder` | `sort` orders X, `order` sorts the tooltip: two words for one notion |
| `sort: 'given'` | `sort: 'data'` | The order of `data` |
| `stack: 'values'`, `'shares'` | `'value'`, `'share'` | Singular everywhere else |

`x`, `y`, `series`, `levels`, `direction`, `best`, `field`, `compute`, `label`, `type`, `part`, `extent`, `bins` do not change.

## How to draw it (`options`)

| Now | Proposed | Reason |
|---|---|---|
| `area`, `areaOpacity`, `absent` | `line.area`, `line.areaOpacity`, `line.missing` | Rule 3; missing: lexicon |
| `line` read by the radar | `radar.width`, `points`, `area`, `areaOpacity`, `missing` | Rule 3 |
| `bar.radius` read by the funnel | `funnel.cornerRadius` | Rule 3 |
| `bar.radius`, `heat.radius` | `cornerRadius` | A radius is also that of a pie |
| `legible` | `crowdedAbove`, `'none'` for never | Says what it does; the message is `crowded` |
| `histogram.classes` | `histogram.count` | The key of `bins`, which it completes |
| `pie.content` | `pie.labelContent` | Content of what |
| `pie.others.share`, `count` | `minShare`, `maxSlices` | Rule 5 |
| `pie.depth: 0` | `pie.maxLevels: 'all'` | `levels` in the spec; rules 4 and 5 |
| `ranks.top: 0` | `ranking.maxRanks: 'all'` | Rules 4 and 5 |
| `ranks.gap` | `ranking.difference` | `gap` is a room everywhere else |
| `ranks.fade` | `ranking.faded` | Rule 6 |
| `flows.outline` | `sankey.border` | An outline is a shape |
| `gauge.width: 0` | `gauge.thickness: 'auto'` | A share, where `width` is in pixels; rule 4 |
| `gauge.round` | `gauge.rounded` | Rule 6 |
| `gauge.bands` | `gauge.zones` | A band is that of a guide |
| `units.mark` | `unit.shape` | `heat.shape` has the same values |
| `units.layout: 'half'` | `'half-circle'` | Rule 8 |
| `units.count` | `unit.by` | `count` is a number elsewhere |
| `units.each: 0` | `unit.perMark: 'auto'` | Rule 4 |
| `units.columns: 0` | `unit.marksPerRow: 'auto'` | `columns` is a layout, and a form of data |
| `units.across: 0` | `unit.partsPerRow: 'auto'` | Pairs with the one above |
| `units.most` | `unit.maxMarks` | Rule 5 |
| `units.total` | `unit.marks` | A total is a sum of figures |
| `units.turn` | `unit.rotation` | |
| `units.neck`, `tube` | `unit.neckWidth`, `neckHeight` | Two sizes of one thing |
| `pie.others.count: 0` | `pie.others.maxSlices: 'all'` | Rule 4 |
| `units.whole`, `sweep`, `rows: 0`, `hole: null` | same names, `'auto'` | Rule 4 |
| `heat.scale: 'one'`, `'two'` | `heatmap.diverging: false`, `true` (`'auto'`) | Rule 9; `scale` is that of an axis |
| `heat.middle` | `heatmap.midpoint` | |
| `heat.under` | `heatmap.colorBelow` | Pairs with `color` |
| `heat.steps: 0` | `heatmap.shades: 'auto'` | "Step": lexicon |
| `heat.stretch` | `heatmap.stretched` | Rule 6 |
| `funnel.joined`, `shares` | unchanged | |
| `min: null`, `max: null` (axes, gauge, heatmap) | `'auto'` | Rule 4 |
| `color: ''` | `'auto'` | Rule 4 |
| `axes.x.zero` | `fromZero` | Says what it does |
| `axes.x.labels.maxSize` | `maxLength` | A size is a width and a height |
| `title.size`, `subtitle.size` | `fontSize` | Same |
| `legend.single` | `singleSeries` | |
| `tooltip.order` | `tooltip.sort` | One word for the order |
| `tooltip.trigger: 'group'` | `'x'` | What it reads |
| `tooltip.tone: 'dark'`, `'surface'` | `tooltip.background: 'dark'`, `'page'` | |

`size`, `interactive`, `colors`, `colorsByName`, `edges`, `guides`, `references`, `valueLabels` and the keys not named here do not change.

Types that follow: `HeatOptions` → `HeatmapOptions`, `UnitOptions` stays, `RankOptions` → `RankingOptions`, `FlowOptions` → `SankeyOptions`, `GaugeBand` → `GaugeZone`, `OutlineName` → `ShapeName`, `OwnOutline` → `CustomShape` (`box` → `viewBox`), `OwnImage` → `CustomImage` (`tint` → `tinted`). `RadarOptions` is new.

## Functions, types and data

| Now | Proposed | Reason |
|---|---|---|
| `provider` | `data` | Decided |
| `dataProvider(rows)` | `dataSource(rows)` | "Provider" leaves; it makes a source |
| `DataProvider` | `DataSource` | Same |
| `capabilities.steps`, `slices` | `periods`, `intervals` | Lexicon |
| `ChartTable.absent` | `empty` | Rows of a group without data |
| `ChartTable.classes`, `NumberClass` | `bins`, `Bin` | Lexicon |
| `settleOptions`, `SettledOptions` | `completeOptions`, `CompleteOptions` | Plain word |
| `PALETTE` | `DEFAULT_COLORS` | It is a list of colors |
| `OWN_PALETTES` | `ABSCISSE_PALETTES` | Own to whom |
| `lchOf`, `colorOf` | `toLch`, `fromLch` | As `toSvg` |
| `blindDistance` | `colorBlindDistance` | |
| `inkOn` | `textColorOn` | |
| `LEAST_CONTRAST`, `LEAST_DISTANCE` | `MIN_CONTRAST`, `MIN_DISTANCE` | Rule 5 |
| `TextPlace: 'weekday'` | removed: `format` receives the part of the date, `'day-of-week'` | A part of a date says what a value is, a place where it is written |

`createChart`, `update`, `on`, `toSvg`, `destroy`, `pick`, `state`, `format`, `describe`, `describeInEnglish`, `mergeOptions`, `tableFromRows`, `ChartError` and `<abscisse-chart>` do not change.

The Vue component `<Abscisse>` becomes **`<AbscisseChart>`** **[decided]**: the library is Abscisse, what is drawn is a chart, and the element is already `<abscisse-chart>`. The class of that element is `AbscisseChartElement`, so that no two things share a name.

## Theme and messages

- `--abscisse-line` becomes `--abscisse-axis`: a line is a kind. `--abscisse-tooltip` becomes `--abscisse-tooltip-surface`, as `--abscisse-surface`.
- The code of a message names its subject, then what is told: `sankey-loop`, `unit-negative`, `pie-one-figure`. One that concerns a kind starts with that kind. The texts use the words of the lexicon.

## Internal names

- A folder or a file of `src/scene/` bears the name of its kind: `flows/` → `sankey/`, `ranks/` → `ranking/`, `units/` → `unit/`, `bars.ts` → `bar/`, `lines.ts` → `line/`.
- One role, one form: `place…` computes positions, `draw…` makes shapes, `…Of` reads or makes a value (`notesOfPie`, `sentenceOf`). `tell`, `say` and `write` leave the names of the functions.
- Plain words over learned ones: `abscissa.ts` and `ordinate.ts` → `xAxis.ts` and `yAxis.ts`; `lying.ts` → `horizontalBars.ts`.
- A name that two files gave to two things (`Slice`, `Step`, `Placed`, `Part`, `Fill`, `Measure`, `ringsOf`) has one per thing; one thing declared several times (`Point`) is declared once.

## Defaults

The defaults were read with the names. None changes what is drawn: those written 0, `null` or `''` only become `'auto'`, `'all'` or `'none'`.

## In Prisme

The names that Prisme saves are those of Abscisse, wherever both name one thing: kinds, settings (`heat.shape` → `heatmap.shape`) and their values, in the preferences, the result tabs and the notebooks. Its code, its files and the keys of its texts follow too. v1.0.0 has saved charts under the former names: a migration of the internal database renames them, and a test compares each chart before and after.
