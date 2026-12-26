# Abscisse: progress

> | Status | Created | Work started | Finished | Last change | Released |
> |---|---|---|---|---|---|
> | 🚧 Under way | 2026-12-26 | 2026-12-26 | — | 2026-12-26 | — |
>
> **Left**: the choices of step 2, then steps 3 to 15.

The course of the work and its outcome are in the [conclusion](#conclusion).

Steps of the first version of Abscisse, the charting library of Prisme: a result drawn as a chart, in the editor and in the notebook. Each step is worked on a local branch of its own, with its tests and its texts in the five languages; its boxes are ticked as the work is done (⬜ to do, ✅ done), and its result is shown to the maintainer before the next step starts. This roadmap prevails over the study.

- Contracts, examples, rendering, kinds and maps: `docs/ideas/CHART-LIBRARY.md`.
- Comparison of the libraries, and why one of our own: `docs/ideas/CHARTS.md`.
- Computations asked of the Pivoteur: `docs/roadmaps/PIVOTER.md`, section 7.

## Decisions

Validated on 2026-12-26.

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
10. **By free slice**, a number and a unit (10 minutes, 2 months, 5 years). Every slice lasts the same, counted without a break from a fixed origin, which can be changed: a shortened slice would show a fall that does not exist. The rule is that of [`time_bucket`](https://duckdb.org/docs/2.0/sql/functions/timestamp.html) in DuckDB, so that a chart and the SQL agree: from 2000-01-01 for months and coarser units, else from 2000-01-03, a Monday. It is measured at step 3 before it is relied on.
11. **By part**, all years together: quarter, month, week, day of the month, day of the week, hour, minute, second.
12. **First and last slices at the extent of the data**, on by default: a narrower bar, a dashed line. Turned off, a warning written in the chart follows it into a PDF. The figures never change. The extent is read in the data, or given by two bounds.

Kinds:

13. **Pie**: one ring per level, the children in shades of their parent; a click zooms, a click at the center goes back. The chart warns beyond three levels. The donut is the same kind with a hole, and a thumbnail of its own in the choice of the kind; its center shows nothing, the total, a title, or both.
14. **Labels of the pie outside**, joined by a bent line, never one over another: name, value, share. When room lacks, the pie shrinks, then the labels of the smallest slices go to the tooltip. With several levels, the outer ring alone has its labels outside. The legend, useless then, hides.
15. **"Autres"**: the slices under a threshold, a least share, a number of slices, or both. A slice alone under it keeps its name.
16. **Ranking**, two forms: with a period, the rank of each series at each date (bump chart), described as « Le chassé-croisé des séries : qui dépasse qui, période après période (bump chart) »; without, an extended podium: three steps with rank, name and value, the first at the center, then the rest of the ranking below, without bars. The height of a step tells the rank, the values tell the gap. Equal values share a rank; the best is the highest value or the lowest.

Colors:

17. **24 colors**: 8 distinct ones drawn from those of Prisme, each with a lighter and a darker one, given in that order; beyond, the smallest series go to "Autres". The same in light and dark, unless shades prove too close. A series keeps its color when others are filtered, sorted or hidden.
18. **3 grays**, for "Autres" and for a series set back, never given by default. Good / warning / bad are offered, never given by default.
19. **Watched, without blocking**: colors distinct for a color-blind reader, shades distinct from one another. The legend and the tooltip always name the series.
20. **`UiColorPicker`**, in `web/src/components/ui/`, over the color components of Reka UI: palette, colors of state, free color, « Couleur automatique ». A color hard to read is told, never refused. Abscisse receives colors and offers no choice of them.

Settings:

21. **Preferences > Graphiques** sets the defaults of every chart. A chart saves only what is changed in it; « Rétablir » gives it back to the preferences. The settings tied to the data exist in each chart alone.
22. **Preferences widened** from 66.5 to 90 rem at most, for the sections, the settings and a preview, confirmed on the mock-ups. Charts are built first, as their content sets the width; the ten other sections are then adapted once, and checked one by one.

## Settings

The default is between brackets, and is set in Preferences > Graphiques.

| Category | Settings with a default | In each chart alone |
|---|---|---|
| Data | — | kind, X, Y, series, levels, names shown, grouping and extent of the dates, aggregate (or none), order, periods without a row and their value |
| Lines | curve (straight), width (2 px), points (none), area (when stacked), points without a value (line cut) | stack |
| Bars | corners (1 px), largest width (40 px) | direction, stack |
| Pie | hole (0; donut: 60%), center (total), labels (outside, name and share), "Autres" (under 2%, or beyond 8 slices), levels shown (all), width of the rings (equal) | — |
| Histogram | number of classes (20), empty classes (at 0) | width and bounds of the classes |
| Sankey | gap between flows (0 px), elbow (70%), outline (1 px), gap between nodes (18 px), width of the nodes (12 px), opacity (45%) | — |
| Ranking | ranks shown (all), turn (50%), names (both sides), gap with the first (no) | best rank: highest or lowest value |
| Dates | first and last slices at the extent of the data (yes) | — |
| Axes | grid (horizontal), room of the labels (90 px), labels too long (dates and numbers: one in two; categories: cut, whole in the tooltip), start at 0 (bars: always; lines: no) | title, lowest, highest, linear or logarithmic |
| Guides | vertical (line on lines, band on bars), horizontal (none), value on the axes (no) | fixed lines: target, threshold |
| Texts | legend (top), hidden for a single series (yes), labels of the values (none), hidden when they overlap (yes), decimals of the shares (1), large numbers shortened on the axes (no) | — |
| Tooltip | trigger (position on X), content (every series), order (that of the series), color (yes), total (no), shares (no), background (dark), opacity (75%) | — |
| General | palette (that of Prisme), kind at creation (bars), animations (yes, unless reduced motion is asked), height in the notebook (set on the mock-ups), warning of legibility (50 categories) | color of a series, fixed size, plain drawing |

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
- ⬜ Choices of the maintainer: palette, podium, form of the settings, form of the preferences, what shows at first

## 3. Base

- ⬜ Package, build, tests, rules of ESLint: no import of Prisme, no import of a wrapper in the core
- ⬜ Contracts, settings merged and checked, errors that name the faulty setting
- ⬜ `time_bucket` of DuckDB measured; grouping of the dates (decisions 9 to 12)
- ⬜ `dataProvider`, `tableFromRows`
- ⬜ Chain: settings, question, reading, table, preparation, scales, texts, layout, drawing, interaction, life of the chart
- ⬜ Vue component and HTML element, one suite of tests for both
- ⬜ Example page without Prisme nor Vue, run again at each kind added

## 4. Lines

- ⬜ Axes of numbers and dates, areas, stacks in values or in %, points without a value
- ⬜ First and last slices (decision 12)
- ⬜ Large results reduced without losing a peak, and told

## 5. Bars

- ⬜ Side by side, stacked, in %, vertical, horizontal, sorted, negative values
- ⬜ Warning of legibility beyond a number of categories

## 6. Around the marks

- ⬜ Tooltip, guides, fixed lines, legend, labels that never overlap
- ⬜ Keyboard, screen readers

## 7. Pivoteur

- ⬜ Computations asked of the engine (`docs/roadmaps/PIVOTER.md`, section 7), classes of numbers excepted
- ⬜ `pivotProvider`; tests that compare its figures with those of the table, and its dates with those of `dataProvider`

## 8. Pie and donut

- ⬜ One level, then several with the zoom (decision 13)
- ⬜ Labels outside, "Autres" (decisions 14 and 15), message for negative values

## 9. Histogram

- ⬜ Classes of numbers in the Pivoteur, by width or by number, for the pivot tables too
- ⬜ Drawing; empty classes at 0 or left out; rows out of the bounds counted and told

## 10. Sankey

- ⬜ Flows with elbow, gap and outline; message that names a loop

## 11. Ranking

- ⬜ With a period: bump chart
- ⬜ Without: extended podium, after the drawing chosen

## 12. Preferences

- ⬜ `UiColorPicker`
- ⬜ Section « Graphiques » with its preview, saved in the database
- ⬜ The ten other sections adapted, checked one by one: before and after, light and dark, five languages, small screen, 150%, keyboard
- ⬜ Tried by the maintainer

## 13. Editor

- ⬜ The six kinds in the result tab, settings saved with it, drawing that follows the reception at the pace set for the Pivoteur
- ⬜ Tried by the maintainer

## 14. Notebook

- ⬜ The six kinds in a SQL cell
- ⬜ Chart cell: source by its name, out of date, **Tout exécuter**, links between cells
- ⬜ Tried by the maintainer

## 15. Finish

- ⬜ Measures in `docs/reference/PERFORMANCES.md`, documents, README of Abscisse, contracts read again after the trials

## Conclusion

Written on 2026-12-26; the dates come from the history of Git.

| Date | Event |
|---|---|
| 2026-12-25 | Libraries compared, Abscisse designed (`docs/ideas/CHARTS.md`, `docs/ideas/CHART-LIBRARY.md`) |
| 2026-12-26 | Plan validated, roadmap created, work started |
| 2026-12-26 | Mock-ups drawn, choices awaited |

**Left**: the choices of step 2, then steps 3 to 15. The conclusion is completed as the steps are done.
