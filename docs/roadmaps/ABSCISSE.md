# Abscisse: progress

> | Status | Created | Work started | Finished | Last change | Released |
> |---|---|---|---|---|---|
> | ✅ Finished | 2026-12-26 | 2026-12-26 | 2026-12-27 | 2026-12-27 | v1.0.0 (2026-12-27) |
>
> **Left**: nothing.

The course of the work and its outcome are in the [conclusion](#conclusion).

Steps of the first version of Abscisse, the charting library of Prisme: a result drawn as a chart, in the editor and in the notebook. Each step is worked on a local branch of its own, with its tests and its texts in the five languages; its boxes are ticked as the work is done (⬜ to do, ✅ done), and its result is shown to the maintainer before the next step starts. This roadmap prevails over the study.

- Contracts, examples, rendering, kinds and maps: `docs/ideas/CHART-LIBRARY.md`.
- Comparison of the libraries, and why one of our own: `docs/ideas/CHARTS.md`.
- Computations asked of the Pivoteur: `docs/roadmaps/PIVOTER.md`, section 7.

## Decisions

Validated on 2026-12-26; decisions 11, 16, 17, 21 and 22 completed on 2026-12-27, after the first mock-ups, and 23 to 27 added.

Scope:

1. **Six kinds**, in the editor and in the notebook: lines, bars, pie and donut, histogram, Sankey, ranking.
2. **One component in three places**: the result tab of an editor and the SQL cell of a notebook, where it takes the place of the grid, and a chart cell of the notebook. Same kinds, same settings, same computations.
3. **Never a wrong chart in silence**: waiting, empty, in error, reduced or incomplete are states always shown.
4. **In this repository**, `packages/abscisse/`, for the whole roadmap. Its own repository, npm and its site come later, in another roadmap (`docs/ideas/CHART-LIBRARY.md`, section 9).

Library:

5. **The core knows neither Prisme, nor the Pivoteur, nor a framework.** It is in strict TypeScript, receives plain JSON that it never modifies, touches its own element alone, keeps nothing global, and can be imported on a server.
6. **D3 computes, Abscisse draws**, in SVG: `d3-scale`, `d3-shape`, `d3-array`, `d3-sankey`, `d3-hierarchy`, dependencies of Abscisse and never of Prisme. A module that computes is welcome, one that draws is not (`d3-selection`, `d3-axis`, `d3-transition`): they write in the page, which would end the layout tested without a browser and the export as a text. `d3-zoom` is looked at again if the zoom is asked for.
7. **One contract for every wrapper**: `createChart`, `update`, `on`, `destroy`. Two wrappers from the start, which prove that it holds: the Vue component (`abscisse/vue`) and the HTML element `<abscisse-chart>` (`abscisse/element`), for a plain page, htmx and the other frameworks. One suite of tests runs on all of them.
8. **Data**: the chart asks a provider, which answers with a table in typed columns. Without `compute` the values are drawn as they are; with it, the provider groups and computes. `dataProvider` comes with Abscisse; `pivotProvider`, over the engine of the Pivoteur, stays in Prisme.

Dates:

9. **By period**: century, decade, year, half-year, quarter, month, ISO week, day, hour, minute, second, millisecond, microsecond.
10. **By free slice**, a number and a unit (10 minutes, 2 months, 5 years). Every slice lasts the same, counted without a break from a fixed origin, which can be changed: a shortened slice would show a fall that does not exist. The rule is that of [`time_bucket`](https://duckdb.org/docs/2.0/sql/functions/timestamp.html) in DuckDB, so that a chart and the SQL agree: from 2000-01-01 for months and coarser units, else from 2000-01-03, a Monday. Measured on DuckDB 2.0.1 on 2026-12-27 (`docs/reference/SQL-COMPARISON.md`, section 3.24).
11. **By part**, all years together: quarter, month, week, day of the month, day of the week, hour, minute, second. A choice apart from the periods, since the year is lost: the chart writes under its axis which dates it adds up, and « Une série par année » keeps the years apart.
12. **First and last slices at the extent of the data**, on by default: a narrower bar, a dashed line. Turned off, a warning written in the chart follows it into a PDF. The figures never change. The extent is read in the data, or given by two bounds.

Kinds:

13. **Pie**: one ring per level, the children in shades of their parent; a click zooms, a click at the center goes back. The chart warns beyond three levels. The donut is the same kind with a hole, and a thumbnail of its own in the choice of the kind; its center shows nothing, the total, a title, or both.
14. **Labels of the pie outside**, joined by a bent line, never one over another: name, value, share. When room lacks, the pie shrinks, then the labels of the smallest slices go to the tooltip. With several levels, the outer ring alone has its labels outside. The legend, useless then, hides.
15. **"Autres"**: the slices under a threshold, a least share, a number of slices, or both. A slice alone under it keeps its name.
16. **Ranking**, two forms: with a period, the rank of each series at each date (bump chart), described as « Le chassé-croisé des séries : qui dépasse qui, période après période (bump chart) »; without, an extended podium: three steps with rank, name and value, the first at the center, then the rest of the ranking below, without bars. The height of a step tells the rank, the values tell the gap. Equal values share a rank; the best is the highest value or the lowest. Drawing chosen: three flat steps (« Trois marches »).

Colors:

17. **24 colors**: 8 distinct ones drawn from those of Prisme, each with a lighter and a darker one, given in that order; beyond, the smallest series go to "Autres". The same in light and dark. The lighter and the darker one lie at least 17 (OKLab distance × 100) from the color: the first drawings, at 5.5 to 8, were too close. The price is that these shades no longer all reach a contrast of 3 on both backgrounds. A series keeps its color when others are filtered, sorted or hidden.
18. **3 grays**, for "Autres" and for a series set back, never given by default. Good / warning / bad are offered, never given by default.
19. **Watched, without blocking**: colors distinct for a color-blind reader, shades distinct from one another. The legend and the tooltip always name the series.
20. **`UiColorPicker`**, in `web/src/components/ui/`, over the color components of Reka UI: palette, colors of state, free color, « Couleur automatique ». A color hard to read is told, never refused. Abscisse receives colors and offers no choice of them.

Settings:

21. **Preferences > Graphiques** sets the defaults of every chart. A chart saves only what is changed in it; « Rétablir » gives it back to the preferences. The settings tied to the data exist in each chart alone. In a chart, the settings are open at first, one category at a time, « Apparence » first, and follow the selected chart. Their order is the kind, « Données », « Apparence », then the others. They stand beside the chart, at its right, with a column of icons, one per category, whose tooltip opens on the left.
22. **Preferences widened** from 66.5 to 90 rem at most, for the sections, the settings and a preview, in a window over the page. Charts are built first, as their content sets the width; the ten other sections are then adapted once, and checked one by one: the title and the purpose of a group on the left, its settings on the right.

Added after the first mock-ups:

23. **Known palettes**, beside the three of Prisme: Metabase, Power BI, Tableau 10, Excel, ECharts, D3, Observable, ColorBrewer Dark2, Okabe-Ito. Their colors are kept as they are, with the same measures shown. « Vive », of Prisme, is the default, changed in Preferences > Graphiques. The colors of Excel 2023 are not confirmed by a source yet.
24. **Palettes of the user**, made from one color or from any palette: up to 12 colors, ordered by drag and drop or with the keyboard, each with its two shades computed, then changed by hand if wanted. Legibility is told, never enforced. Made in Preferences > Graphiques, beside the preview.
25. **The axis of dates on two rows**: the month, quarter or day, then the year (the month and the year for days), with a separator between two years. No grouping by period loses the year.
26. **Numbers**: large numbers shortened never, on the axes, on the axes and the labels, or everywhere, with their number of decimals (12,690 with one decimal: « 12,7 k »); as a number or as money, whose base currency is a preference, the euro at first (« 12,7 k€ »). A currency is a format: nothing is converted. Unless shortened everywhere, the tooltip keeps the exact value.
27. **Order of the series** set by drag and drop or with the keyboard, in « Apparence »; a series keeps its color when it moves. **Fixed lines**: as many as wanted, each with its name, its value and its color. **Stacked areas**: opacity set by the user, lines and points drawn over every area.

## Settings

The default is between brackets, and is set in Preferences > Graphiques.

| Category | Settings with a default | In each chart alone |
|---|---|---|
| Look | palette (« Vive »), kind at creation (bars), animations (yes, unless reduced motion is asked), height in the notebook (set on the mock-ups), warning of legibility (50 categories) | order and color of the series, fixed size, plain drawing |
| Data | — | kind, X, Y, series, levels, names shown, grouping and extent of the dates, aggregate (or none), order, periods without a row and their value |
| Lines | curve (straight), width (2 px), points (none), area (when stacked), opacity of the areas (25%), points without a value (line cut) | stack |
| Bars | corners (1 px), largest width (40 px) | direction, stack |
| Pie | hole (0; donut: 60%), center (total), labels (outside, name and share), "Autres" (under 2%, or beyond 8 slices), levels shown (all), width of the rings (equal) | — |
| Histogram | number of classes (20), empty classes (at 0) | width and bounds of the classes |
| Sankey | gap between flows (0 px), elbow (70%), outline (1 px), gap between nodes (18 px), width of the nodes (12 px), opacity (45%) | — |
| Ranking | ranks shown (all), thickness of the lines (3 px), other series lighter under the pointer (yes), turn (50%), names (both sides), gap with the first (no) | best rank: highest or lowest value |
| Dates | first and last slices at the extent of the data (yes) | — |
| Numbers | format (number), currency (euro), large numbers shortened (never), their decimals (1), decimals (those of the data), decimals of the shares (1) | — |
| Axes | grid (horizontal), room of the labels (90 px), labels too long (dates and numbers: one in two; categories: cut, whole in the tooltip), start at 0 (bars: yes, unless a bound is given; lines: no) | title, lowest, highest, linear or logarithmic |
| Guides | vertical (line on lines, band on bars), horizontal (none), value on the axes (no) | fixed lines, each with its name, value and color |
| Texts | sizes, side and weight of the title (16 px, left, bold) and of the subtitle (13 px, left, regular), legend (top), hidden for a single series (yes), labels of the values (none), hidden when they overlap (yes) | — |
| Tooltip | trigger (anywhere on the chart), position (near the pointer), content (every series), order (that of the series), color (yes), total (no), shares (no), background (dark), opacity (85%) | — |

## 1. Documents

- ✅ Studies sorted: comparison in `CHARTS.md`, closed with a status; library in `CHART-LIBRARY.md`; computations in `PIVOTER.md`, section 7
- ✅ This roadmap
- ✅ Contracts of the study extended to the decisions above

## 2. Mock-ups

In a [new artifact](https://claude.ai/artifact/9fMuC6iqNQ2qtkkJ7DWKVL) that starts from the [board of the study](https://claude.ai/artifact/121D8ErMvPZnMYL2VAoRKY), left as it is; light and dark, with long names, a narrow frame and negative values.

- ✅ Chart in its three places
- ✅ Every setting by category, in two forms: panel on the right, or beside the chart
- ✅ Three palettes on the six kinds, with 1, 3, 8 and 24 series, and the result of the checks; `UiColorPicker` closed and open
- ✅ Three drawings of the extended podium, equal ranks and fewer than three items included
- ✅ Pie with one, two and three levels, and donut
- ✅ Preferences > Graphiques with its preview: window of 90 rem on screens of 1,366 and 1,920 pixels, with the present sections at that width; and one proposal as a modal tab, the other tabs inactive until **Enregistrer** or **Annuler**
- ✅ Choices of the maintainer: palette « Vive » by default, podium in three steps, settings beside the chart, preferences in a window, chart shown first with its settings open
- ✅ Second version after these choices: shades further apart, known palettes, making of a palette, dates that keep the year, numbers and money, order of the series, several fixed lines, stacked areas, the ten other sections of the preferences at 90 rem
- ✅ Second version approved

## 3. Base

- ✅ Package, build, tests, rules of ESLint: no import of Prisme, no import of a wrapper in the core
- ✅ Contracts, settings merged and checked, errors that name the faulty setting
- ✅ `time_bucket` of DuckDB measured; grouping of the dates (decisions 9 to 12)
- ✅ `dataProvider`, `tableFromRows`
- ✅ Chain: settings, question, reading, table, preparation, scales, texts, layout, drawing, interaction, life of the chart
- ✅ Vue component and HTML element, one suite of tests for both
- ✅ Example page without Prisme nor Vue, run again at each kind added

## 4. Lines

- ✅ Axes of numbers and dates, areas, stacks in values or in %, points without a value
- ✅ First and last slices (decision 12); a slice counts as whole from 98%
- ✅ Large results reduced without losing a peak, and told (`docs/reference/PERFORMANCES.md`, section 30)

## 5. Bars

- ✅ Side by side, stacked, in %, vertical, horizontal, sorted, negative values
- ✅ Warning of legibility beyond a number of categories (`legible`, 50); dates do not count, as they are read as a whole

## 6. Around the marks

- ✅ Tooltip, guides, fixed lines, legend, labels that never overlap (`docs/reference/PERFORMANCES.md`, section 32)
- ✅ Keyboard, screen readers
- ✅ Title and subtitle, each with its text, side, size, weight and color (added on 2026-12-27)

## 7. Pivoteur

- ✅ Computations asked of the engine (`docs/roadmaps/PIVOTER.md`, section 7), classes of numbers excepted
- ✅ `pivotProvider`; tests that compare its figures with those of the table, and its dates with those of `dataProvider`

## 8. Pie and donut

- ✅ One level, then several with the zoom (decision 13)
- ✅ Labels outside, "Autres" (decisions 14 and 15), message for negative values

## 9. Histogram

- ✅ Classes of numbers in the Pivoteur, by width or by number, for the pivot tables too
- ✅ Drawing; empty classes at 0 or left out; rows out of the bounds counted and told

## 10. Sankey

- ✅ Flows with elbow, gap and outline; message that names a loop

## 11. Ranking

- ✅ With a period: bump chart
- ✅ Without: extended podium, after the drawing chosen

## 12. Preferences

- ✅ `UiColorPicker`
- ✅ Known palettes, palettes of the user (decisions 23 and 24)
- ✅ Section « Graphiques » with its preview, saved in the database
- ✅ The ten other sections adapted, checked one by one: before and after, light and dark, five languages, small screen, 150%, keyboard
- ✅ Tried by the maintainer

## 13. Editor

- ✅ The six kinds in the result tab, settings saved with it, drawing that follows the reception at the pace set for the Pivoteur
- ✅ Tried by the maintainer

## 14. Notebook

- ✅ The six kinds in a SQL cell
- ✅ Chart cell: source by its name, out of date, **Tout exécuter**, links between cells
- ✅ Tried by the maintainer

## 15. Finish

- ✅ Measures in `docs/reference/PERFORMANCES.md`, documents, README of Abscisse, contracts compared with the types of the code

## Conclusion

Written on 2026-12-26; the dates come from the history of Git.

| Date | Event |
|---|---|
| 2026-12-25 | Libraries compared, Abscisse designed (`docs/ideas/CHARTS.md`, `docs/ideas/CHART-LIBRARY.md`) |
| 2026-12-26 | Plan validated, roadmap created, work started |
| 2026-12-26 | Mock-ups drawn |
| 2026-12-27 | Choices of the maintainer, mock-ups drawn again and approved, decisions 23 to 27 |
| 2026-12-27 | Base of the library, `packages/abscisse/` (step 3) |
| 2026-12-27 | Lines (step 4) |
| 2026-12-27 | Bars (step 5) |
| 2026-12-27 | Around the marks (step 6) |
| 2026-12-27 | Computations of the Pivoteur for the charts, `pivotProvider` (step 7) |
| 2026-12-27 | Pie and donut (step 8) |
| 2026-12-27 | Histogram (step 9) |
| 2026-12-27 | Sankey (step 10) |
| 2026-12-27 | Ranking (step 11) |
| 2026-12-27 | Preferences > Graphiques, palettes, the other sections at 90 rem (step 12) |
| 2026-12-27 | Charts in the result tabs of the editor (step 13) |
| 2026-12-27 | Charts in the SQL cells of a notebook, chart cell (step 14) |
| 2026-12-27 | Measures, README of Abscisse, contracts compared with the code (step 15) |
| 2026-12-27 | Radar |
| 2026-12-27 | Funnel |
| 2026-12-27 | Changes after the trials: order of the settings, place of the tooltip, funnel to the right, lines of a ranking, even spaces in stacked bars |
| 2026-12-27 | Tried and closed by the maintainer |
| 2026-12-27 | Released in Prisme v1.0.0 |

What changed on the way:

- Numbers and dates stand on X where their value says, where the mock-ups spread them evenly: dates that come irregularly showed slopes that do not exist.
- A line beyond the bounds given to an axis is cut by computation, without a mask of SVG, which needs a name unique in the page; the points left out are counted under the chart.
- `format` is told where a value is written: a date (`tick`), the longer period under it (`tier`), a share (`share`).
- Bars start at 0 by default, but a bound given is applied even when it leaves 0 out, without a warning: the axes and the labels show the scale and the values. For the same reason, a bound given is always written on its axis, for lines too. On a logarithmic axis, which has no 0, bars start at the power of ten under the smallest figure, or at the bound given: their ends tell the figures, their lengths no longer compare them. A stack is refused there, as its parts would have no length to read.
- Numbers on X stand side by side under bars, which show categories, and where their value says under lines. Dates stand where they fall under both.
- A slice covered in part narrows the whole group of bars, which stay together, down to 3 pixels a bar: 5 days out of a quarter would not be seen.
- The legend, the fixed lines and the labels of the values belong to the drawing, hence to its export; the tooltip and the guides belong to the page.
- A fixed line stands at a date between two slices too: on 14 February, it crosses the month of February at its middle.
- The drawing is a slider for a screen reader, which reads the figures of each X as the arrows move.
- The numbers shortened and the money (decision 26) belong to `format`, hence to Prisme, with the preferences (step 12).
- `web/` compiles Abscisse from its sources, under an alias, since `pivotProvider` (step 7): a dependency `file:` would need the library built at each change.
- `pivotProvider` puts X in the rows of the table and the series in its columns, asks for the first and last dates and for the number of rows without a date in the same table. The texts come in the order of the rows (step 13), which an `ORDER BY` decides.
- "Autres" opens as any slice does: a click shows what it gathers, each with a color of its own. When every slice is under the least share, the number alone counts, or the pie would be one gray disc.
- Two slices drawn never share a color: those drawn take the first colors, in the order of the data, before those gathered.
- With several levels, the legend stays, since the labels name the outer ring alone; the inner rings write the names that they can hold.
- A pie zoomed on has a hole, even without the donut: it names the slice and takes the click that goes back.
- The center of the donut shows the name of the figure as its title: the title of the chart is above the drawing already.
- Shares of a computation that does not add up (average, lowest, highest) are drawn with a warning: their total is no figure of the data.
- What a reader points goes through one contract (`scene/surface.ts`): the axes have theirs, the pie its own, and the kinds to come bring theirs.
- The slice read of a pie is marked by a veil, without an outline.
- A number of classes is a most: their width stays round, 1, 2 or 5 followed by zeros. Between two bounds given, the number is exact, and the width what it can be.
- The bars of a histogram go from one bound of their class to the other, and the bounds are written under their edges. Without the empty classes, the others stand side by side, each named by its two bounds.
- The series of a histogram always stand on one another: side by side, their bars would no longer have the width of their class.
- A histogram whose figures are not computed reads X as the start of classes already made, by an SQL query for example.
- A flow without a source or without a target is left out and counted: a NULL on both sides would join flows that have nothing in common.
- A flow takes the color of its target, and that of its source in the last column, where it tells where it comes from.
- The gaps of a Sankey take half of its height at most, whatever is asked, so that the flows stay readable; more than 5,000 flows are refused, as their placing would freeze the page.
- Two equal series of a ranking along periods share their rank and stand one under the other: at the same height, one would hide the other.
- One table of the page describes the settings of the charts (`web/src/components/chart/settings/catalog.ts`): name, text, control, default, kinds. The server keeps a map of values without knowing their names, so that a setting is added in one place; only what differs from the default is saved.
- A donut is a kind of its own for the reader, and a pie with a hole for Abscisse.
- An axis keeps the decimals that its ticks need, whatever the setting: two ticks would otherwise read the same.
- A palette can also be drawn at random, then changed; the preview shows all its colors while it is made.
- What a chart draws is proposed after the types of the columns, and only the choices of the reader are saved, by the names of the columns: a run that brings other columns falls back on the proposal.
- Without a choice, the dates are grouped by the period that suits the time covered by the rows, from the minute to the year: a chart of ten years by day would show nothing.
- Dates grouped all years together (months, days of the week) give one series per year, as long as no other choice is made: the year is never lost in silence.
- A chart keeps the filter of the grid, and the engine of its figures stops when it leaves the screen.
- A chart cell has no run: it shows the state of the cell it draws, and its button runs that cell. **Tout exécuter** runs the SQL cells, and the charts follow.
- A chart cell draws the whole result, as the SQL of another cell reads it, where the chart of a SQL cell keeps the filter of its grid.
- The radar, asked on the way, joined the six kinds after step 15. It reads its figures on the axis of the lines and of the bars, with their settings.
- The funnel, asked on the way too, takes the direction of the bars, and writes the share of the first step and that of the step before: they answer two questions.
- The bars of a stack are parted by one line of a pixel of the screen, on whole pixels: between 1 and 3 pixels wide and blurred before, it looked irregular. Measured on the screen at 100, 125 and 150%.
- A renamed cell keeps its charts: they name it by a choice in a list, which no text of the user holds.

What was delivered: the library, `packages/abscisse/`, with its core, its wrappers for Vue and for plain HTML, its palettes, its examples and its README; `pivotProvider`, which computes the figures by the Pivoteur; the section **Graphiques** of the preferences; charts in the result tabs of the editor and in the SQL cells of a notebook, and the chart cell.

**Left**: nothing in this roadmap. The kinds to come are in section 6 of `docs/ideas/CHART-LIBRARY.md`, the publication in its section 9.
