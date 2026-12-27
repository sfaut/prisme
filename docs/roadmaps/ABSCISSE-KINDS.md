# Abscisse, more kinds: progress

> | Status | Created | Work started | Finished | Last change | Released |
> |---|---|---|---|---|---|
> | ✅ Finished | 2026-12-27 | 2026-12-27 | 2026-12-27 | 2026-12-27 | — |
>
> **Left**: nothing; the kinds are published with the next version of Prisme.

The course of the work and its outcome are in the [conclusion](#conclusion).

Gauge, radial bars, unit chart, waffle and heatmap, after the kinds of `docs/roadmaps/ABSCISSE.md`. All of them were drawn first, on the page of the examples, and validated together; Prisme received them afterwards. Steps are ticked as they are done (⬜ to do, ✅ done).

- Behaviour of each kind: `docs/ideas/CHART-LIBRARY.md`, section 5.
- Documents of ApexCharts read for the comparison: [gauge](https://apexcharts.com/docs/chart-types/gauge-chart/), [radial bars](https://apexcharts.com/javascript-chart-demos/#radialbar-charts), [units](https://apexcharts.com/docs/chart-types/unit-chart/) and [their shapes](https://apexcharts.com/docs/chart-types/unit-shapes/), [waffle](https://apexcharts.com/docs/chart-types/waffle-chart/), [heatmap](https://apexcharts.com/docs/chart-types/heatmap-chart/).

## Decisions

1. **Three kinds for five charts.** `gauge` draws radial bars when it has several rings. `units` draws a waffle when its marks are squares in a grid that count shares. `heatmap` stays apart: its cells are read by their color, where the squares of a waffle are counted.
2. **One contract for all**: the same `x`, `y` and `series`, one group of options per kind (`gauge`, `units`, `heat`), the same legend, title, tooltip and notes. A kind brings its own reading through `Scene.own`, so that the chart no longer knows each one.
3. **Counting, standing and drawing are three choices of the units**, free of one another: a parliament of hearts, or a waffle of people, needs no code.
4. **An outline is a mark and an arrangement**: the ten of the library, or the path of an SVG. They were drawn for Abscisse; nothing is taken from the paid kinds of ApexCharts.
5. **An image is an address**, that of a file being `data:image/…`: the settings stay plain JSON, which an application saves. Other schemes are refused.
6. **Shares are exact**: the greatest remainders give the marks, and their total is always the one asked. A part with a value keeps one mark at least.
7. **Dates**: with a series, units make one drawing per period, a mark having the same value in all. The heatmap has dates on X, or a calendar.
8. **An arrangement is set by hand or left to the room**: opening, hole, rows, turn, order of the parts, marks of a row, groups side by side, tube of the funnel. The cells of a heatmap are squares, unless they are stretched.
9. **Six kinds in the interface for three of the library**: gauge, radial bars, units, waffle, heatmap and calendar, each one with the places and the settings of its own.
10. **Never a wrong chart in silence**: a figure beyond the dial or the colors is told, a cell without data is told from a low one, a negative figure in units is refused.

## Steps

### 1. Gauge and radial bars

- ✅ Dial, arc, needle, zones, targets, rings.
- ✅ Tooltip, keyboard, click, tests, examples.

### 2. Units and waffle

- ✅ Value of a mark, shares, whole.
- ✅ Arrangements: grid, circle, half circle, groups, columns, outlines, each with its settings.
- ✅ Marks: circle, square, ten outlines, path, image.
- ✅ One drawing per value of X, dates included.
- ✅ Tooltip, keyboard, click, tests, examples.

### 3. Heatmap

- ✅ Colors, strip, cells of four forms, calendar.
- ✅ Tooltip, keyboard, click, tests, examples.

### 4. Page of the examples

- ✅ Table of contents, which follows the reading; every mark and every arrangement side by side; an arrangement set by hand.
- ✅ Validated by the maintainer.

### 5. In Prisme

- ✅ Kinds, settings and preferences, in the five languages.
- ✅ Mark by an address or a file, chosen in the settings.
- ✅ Editor, SQL cell and chart cell.

### 6. Measures

- ✅ Time of drawing with the most marks and with a large heatmap, in `docs/reference/PERFORMANCES.md`.

## Conclusion

Written on 2026-12-27; the dates come from the history of Git.

| Date | Event |
|---|---|
| 2026-12-27 | Asked by the maintainer, roadmap created, work started |
| 2026-12-27 | The three kinds drawn on the page of the examples (steps 1 to 4) |
| 2026-12-27 | Drawings validated, kinds in Prisme, measures (steps 5 and 6): finished |
| not yet | Released |

What changed on the way, after the first trial of the examples: the settings of the arrangements, and square cells in the heatmap, which filled the room at first.

**Delivered**: three kinds in Abscisse (`gauge`, `units`, `heatmap`), and six in Prisme, as the reader looks for each by its name: gauge, radial bars, units, waffle, heatmap, calendar. They are in the editors, in the SQL cells and in the chart cells, with their settings in the preferences and beside each chart. A mark is chosen in a list, drawn by an SVG path, or taken from an image, by its address or from a file.

**Left**: nothing. The other kinds considered are in `docs/ideas/CHART-LIBRARY.md`, section 6.
