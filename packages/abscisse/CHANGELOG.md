# Changelog

Versions follow [semantic versioning](https://semver.org/). Until v1.0.0, a minor version may change the API: its notes say how to follow.

## v0.1.0 (not published yet)

First version.

- Eleven kinds of charts, drawn in SVG from plain JSON: line, bar, pie, histogram, ranking, Sankey, radar, funnel, gauge, unit and heatmap.
- Data in rows, in columns, or read from a source; values drawn as they are, or computed: sum, average, count, lowest, highest, by period, by part of a date or by bin.
- In a plain page (`createChart`), in Vue (`abscisse/vue`), as an HTML element (`abscisse/element`), or in one file from a CDN.
- `checkChart`, every error of a chart at once, without drawing it; `schema.json`, the JSON Schema of the settings; `GUIDE.md`, to write a chart from a question.
- Palettes, and measures of their legibility (`abscisse/palette`).
