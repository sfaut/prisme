# Summary of a table

This document gathers the ideas for a summary of a table, the same for every engine, and the questions still open. Nothing is implemented. The subject was raised on 2026-12-05 for the `SUMMARIZE` of DuckDB (`docs/roadmaps/DUCKDB.md`, step 7), then moved here: the other engines have no such statement, and a summary common to the engines is designed once for all of them. The measures are in `docs/reference/SQL-COMPARISON.md`, section 3.20, and section 6 for the SQLite that Prisme ships.

## 1. What `SUMMARIZE` of DuckDB gives

One row per column of the table (measured on 2026-12-05 with DuckDB 1.4.4, on a table of 100 rows):

| Column | Content |
|---|---|
| `column_name`, `column_type` | the column and its type |
| `min`, `max` | as text, the columns summarized having different types |
| `approx_unique` | an estimate of the count of distinct values (98 for 100) |
| `avg`, `std` | as text; NULL for a text column |
| `q25`, `q50`, `q75` | approximate quartiles (24 for an exact first quartile of 24.75) |
| `count` | the count of rows, NULL included |
| `null_percentage` | the share of NULL |

## 2. The same on every engine

Prisme would write, from the columns of the table that the catalog knows, one aggregate per statistic and per column; on MySQL and MariaDB, for `t(id INT, nom VARCHAR(50))`:

```sql
SELECT 'id' AS column_name, 'int' AS column_type,
       CAST(MIN(id) AS CHAR) AS min, CAST(MAX(id) AS CHAR) AS max,
       COUNT(DISTINCT id) AS unique_count,
       CAST(AVG(id) AS CHAR) AS avg, CAST(STDDEV_SAMP(id) AS CHAR) AS std,
       COUNT(*) AS count,
       100 * (COUNT(*) - COUNT(id)) / COUNT(*) AS null_percentage
FROM t
UNION ALL
SELECT 'nom', 'varchar(50)', MIN(nom), MAX(nom), COUNT(DISTINCT nom),
       NULL, NULL, COUNT(*), 100 * (COUNT(*) - COUNT(nom)) / COUNT(*)
FROM t
```

What each engine computes (section 3.20 of `docs/reference/SQL-COMPARISON.md`):

| Statistic | MySQL | MariaDB | PostgreSQL | SQLite of Prisme | DuckDB |
|---|---|---|---|---|---|
| min, max, count, NULL, average | yes | yes | yes | yes | yes |
| exact distinct count | yes | yes | yes | yes | yes |
| approximate distinct count | no | no | no | no | `APPROX_COUNT_DISTINCT` |
| standard deviation | `STDDEV_SAMP` | `STDDEV_SAMP` | `STDDEV_SAMP` | no | `STDDEV_SAMP` |
| quartiles | no | window `PERCENTILE_CONT` | `PERCENTILE_CONT` | no | `PERCENTILE_CONT`, `quantile_cont` |
| median | no | window `MEDIAN` | `PERCENTILE_CONT(0.5)` | no | `MEDIAN` |

## 3. Open questions

1. Statistics shown: the common ones only (min, max, distinct values, average, count, share of NULL), or every one an engine computes, a missing one shown as such? Never an approximate value under the name of an exact one, nor the reverse (rule 2 of `CLAUDE.md`): `approx_unique` of DuckDB and an exact `COUNT(DISTINCT)` are two columns, or two names.
2. Cost: one branch per column reads the table once per column. One query computing every aggregate in one reading, its single row then turned into one row per column (by Prisme, or by `UNPIVOT` / `LATERAL` where the engine has them), reads it once. The exact distinct counts are the dearest on a large table.
3. Standard deviation and quartiles where the engine lacks them: computed by Prisme from the rows (all of them read), emulated in SQL (a variance from `SUM(k * k)`, quartiles by `ROW_NUMBER`), or left empty?
4. DuckDB: its `SUMMARIZE` as it is, or the common query, so that every engine shows the same columns?
5. Place: the "⋮" menu of a table or a view in the navigator, which appends the query to the editor and runs it, as "Afficher le contenu"; the query written in the editor, readable and editable.
6. Text of `min` and `max`: the cast to text of each engine (`CAST ... AS CHAR`, `CAST ... AS TEXT`, `VARCHAR`) writes the dates and the numbers its own way.
