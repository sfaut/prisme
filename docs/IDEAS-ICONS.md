# Logos of the engines

This document gathers the ideas for illustrating the connectors with the logos of their engines, and the questions still open. Nothing is implemented: the files are in the repository, their use in the interface comes later. The subject was raised on 2026-12-05.

![Every logo, engine by engine, on a light and a dark ground](IDEAS-ICONS.png)

`IDEAS-ICONS.png` shows every logo of `web/src/assets/engines/`, engine by engine: the small icon first, then each file of the vendor, each on a light and a dark ground, with its file name. The formats a browser does not show (EPS, AI) are only named under their engine.

## 1. Files in the repository

`web/src/assets/engines/` holds two folders (`docs/DEVELOPER.md`, section "Logos of the engines"):

- `mini/`: one small icon per engine or service, drawn on a 16 × 16 grid in its own colors, named after it (`postgresql.svg`, `sql-server.svg`...). 15 icons: Amazon Athena, Amazon Redshift, BigQuery, ClickHouse, Databricks, Druid, MongoDB, MySQL, PostgreSQL, Presto, Snowflake, Spark SQL, SQL Server, SQLite, Starburst (Trino). They were cleaned without any change to their drawing (identical rendering, pixel for pixel, at 16 and 512 px). MariaDB and DuckDB have none.
- `press/<engine>/`: the official files of the engines Prisme serves or plans, as their vendors published them on 2026-12-05, under their original names, the archives unpacked.

## 2. Official files of each engine

| Engine | Source | Files | What is offered |
|---|---|---|---|
| MySQL | [mysql.com/about/legal/logos.html](https://www.mysql.com/about/legal/logos.html) | 24 | The dolphin alone (PNG 170 × 115, EPS), the badges "Powered by MySQL" and "Includes MySQL" in color, black on white (`-bow`) and white on black (`-wob`), in PNG 88 × 31, 125 × 64 and 167 × 86, and in EPS. No SVG. |
| MariaDB | [mariadb.com/about-us/logos](https://mariadb.com/about-us/logos) | 10 | Horizontal and vertical logos, dark and light, in SVG and PNG, plus the two SVG of the site's header. Always with the name written: no seal alone. |
| PostgreSQL | [wiki.postgresql.org/wiki/Logo](https://wiki.postgresql.org/wiki/Logo) | 9 | The elephant Slonik alone, without its name: three colors (SVG, PNG 120 × 120 and 540 × 557, AI), one color blue (SVG, PNG 300 × 300), white (SVG, PNG 120 × 120), black (PNG). |
| SQLite | [sqlite.org/src/dir?name=art](https://sqlite.org/src/dir?name=art) | 6 | `sqlite370` (feather and name) in SVG, JPG, ICO and EPS, and two GIF icons of the feather alone (80 × 90, 243 × 273). |
| DuckDB | [duckdb.org/design](https://duckdb.org/design/) | 12 | Icon, inline logo and stacked logo, each for a light and a dark ground, in SVG and PNG (package `duckdb.zip`). |
| ClickHouse | [clickhouse.com/legal/trademark-policy](https://clickhouse.com/legal/trademark-policy) | 8 | Full logo and logomark alone, black and white, in SVG and PNG (`/static/brand-assets/`). |

Left aside:

- SQLite: `SQLite.eps`, `SQLite.gif`, `SQLite_big.gif`, `SQLiteLogo3.tiff` and `src_logo.gif`, listed in the folder `art` of its repository, could not be downloaded: the site answered an HTML page instead of the file.
- DuckDB: the other packages of its page (DuckLake, DuckLabs, Quack, DuckDB Scales) do not stand for the engine.

## 3. What the board shows

- **Dark mode**: several files disappear on a dark ground, as the vendors publish a version per ground: the black logos of MariaDB and ClickHouse, the black Slonik of PostgreSQL, the dark blue dolphin of MySQL in `mini/`. The PNG badges of MySQL keep their own ground. The interface would pick the file of each mode, or a logo that reads on both (the three colors Slonik, the SQLite feather, the DuckDB icon).
- **Small sizes**: only `mini/`, PostgreSQL's Slonik, ClickHouse's logomark, DuckDB's icon and SQLite's feather are a symbol without a name, fit for 16 to 32 px. MariaDB and MySQL offer no symbol alone in SVG: their small icon would come from `mini/` (MySQL) or be drawn from the seal (MariaDB).

## 4. Places considered

Ideas, not validated:

- the cards of the kinds of source, first step of a creation in the connections manager (`ConnectionManagerTypes.vue`), in place of the generic icons;
- the head of a connection in the connections manager, in place of the icon of its family;
- the line of a source in the object navigator, beside or in place of its flavor badge (`ConnectionFlavorBadge.vue`);
- the list of the connections of the connections manager.

## 5. Open questions

- Which file for each engine and each size, in light and dark mode.
- Icons for MariaDB and DuckDB in `mini/`, drawn on the same 16 × 16 grid.
- What the logo replaces: the icon of the family, the flavor badge, or neither (an addition).
- The weight of the repository: about 3 MB of press files, 1.7 MB of them for MySQL (EPS and PNG badges); the files never used could leave once the choice is made.
