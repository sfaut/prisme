# Readable query plans

This document gathers the ideas kept for showing the plan of a query (`EXPLAIN`, `EXPLAIN ANALYZE`) in a view of its own, the same for every engine. Nothing is implemented, and the work belongs to a later version. Until then, a plan is a result like any other: the grid shows the rows the engine returns, as they are. Settled points are marked **[decided]**, the others stay open (section 5).

## 1. Starting point

- A plan written by the user runs as any statement **[decided]**: the default limit does not apply (`EXPLAIN` takes no `LIMIT`; on DuckDB, Prisme stops reading after the extra row), and an `EXPLAIN ANALYZE` of a write needs the switch of that write, since it runs it (`crates/dialects/src/classify.rs`).
- In the grid, the plan of DuckDB is a single cell holding a drawing of boxes, and that of MySQL (`FORMAT=TREE`, `EXPLAIN ANALYZE`) a single cell of lines starting with `->`: both are hard to read there.

## 2. What each engine returns

Measured on 2026-12-04, on the servers of `compose.yaml` and on DuckDB 2.0.0 (`@duckdb/node-api` of `bench/sql`), with a grouped count over a filtered table.

| Engine | Plan without running | Plan run (actual rows and times) | Structured form |
|---|---|---|---|
| DuckDB 2.0 | `EXPLAIN`: columns `explain_key`, `explain_value`, one row `physical_plan` holding a drawing of boxes, each with its estimated rows (`~7 rows`) | `EXPLAIN ANALYZE`: one row `analyzed_plan`, the same drawing with the total time, then the rows and the time of each operator | `EXPLAIN (ANALYZE, FORMAT JSON)`: a tree of operators (`type`, `extra_info`, `intermediate_rows`, `timing`, `children`), under `RESULT_COLLECTOR` and `EXPLAIN_ANALYZE` |
| MySQL 9.7.4, 26.10.0 | `EXPLAIN FORMAT=TREE`: one column `EXPLAIN`, one cell of lines `-> ...` indented by depth, with cost and estimated rows | `EXPLAIN ANALYZE`: the same lines, with `actual time=first..last rows=N loops=N` | `EXPLAIN ANALYZE FORMAT=JSON`: a tree (`query_plan`, `inputs`, `operation`, `actual_rows`, `actual_loops`, `table_name`, `index_name`...) |
| MySQL 8.0.11 | the classic table; `FORMAT=TREE` unknown (1791) | none: `EXPLAIN ANALYZE` is a syntax error (1064) | `EXPLAIN FORMAT=JSON`, without running |
| MariaDB 10.6.3, 13.0.2 | the classic table (`id`, `select_type`, `table`, `type`, `key`, `rows`, `Extra`...) | `ANALYZE SELECT ...`: the same table with `r_rows` and `r_filtered`; `EXPLAIN ANALYZE` is a syntax error (1064) | `ANALYZE FORMAT=JSON SELECT ...`: a tree (`query_block`, `nested_loop`, `table`, `filesort`, `temporary_table`...) with `r_loops`, `r_rows`, `r_total_time_ms`, `r_table_time_ms`; 13.0.2 adds `query_optimization` and `r_engine_stats` |
| PostgreSQL 12.0 to 19.0 (through the client of Prisme, `docs/reference/SQL-COMPARISON.md`, section 8) | `EXPLAIN`: one column `QUERY PLAN`, one row per line of the plan (its content to measure) | `EXPLAIN ANALYZE`, which runs the statement: `EXPLAIN ANALYZE CREATE TABLE w AS SELECT 1` creates the table (its lines to measure) | `EXPLAIN (ANALYZE, FORMAT JSON)`, also `XML` and `YAML`, with `BUFFERS`, `WAL`, `SETTINGS` ([documentation](https://www.postgresql.org/docs/current/sql-explain.html)): to measure |
| SQLite | `EXPLAIN QUERY PLAN`: rows `id`, `parent`, `notused`, `detail`, a tree by their `parent` | none | the same rows |

The forms differ, but each one describes a tree of operations, and every engine but SQLite (and MySQL 8.0.11) tells its actual rows; DuckDB, MySQL and MariaDB tell times too, PostgreSQL too by its documentation. Of the row of PostgreSQL, only the column `QUERY PLAN` and the run of `EXPLAIN ANALYZE` are measured; its lines and its structured form follow its documentation, to measure on 12.0 and 19.0 before the connector relies on them.

What Prisme does with a plan of PostgreSQL today: `EXPLAIN` takes no `LIMIT`, so Prisme reads it with a capped reading (`docs/roadmaps/POSTGRESQL.md`, decision 21); `EXPLAIN ANALYZE` of a write needs the switch of that write (`EXPLAIN ANALYZE DELETE FROM t` needs **DELETE**, `crates/dialects/src/postgresql/classify.rs`). While it runs, its progress is that of any statement (`crates/connectors/src/postgresql/progress.rs`): what it waits for, or the phase of a command that has a view of its progress. The module `auto_explain`, loaded by `LOAD 'auto_explain'` under the switch **Extensions**, writes the plans to the log of the server, which Prisme does not read.

## 3. One model for every engine

- **A neutral tree of the plan**, filled by each connector from the structured form of its engine, as the progress of a statement (`ExecutionProgress`): each node holds its operation, its details (table, index, condition, groups...), its estimated and actual rows, its loops, its own time and that of its subtree when the engine tells them, and its children. What an engine does not tell stays empty.
- **One view for every engine**: an indented tree, as the object navigator; on each line the operation and its details, the estimated rows beside the actual ones (a large gap points at a wrong estimate), and the own time of the operation.
- **Order of the work**: the model and the view with DuckDB first, then MySQL, MariaDB, PostgreSQL and SQLite, each in a change of its own.

## 4. How the plan is asked for

- **A button of the editor**, beside "Exécuter": it runs the statement under the cursor in the plan form of its engine, and opens the plan in a result tab. The plans written by the user stay in the grid.
- **Two actions**: "Plan", without running (estimates only), and "Analyser", which runs the statement (actual rows and times); on MySQL 8.0.11 and SQLite, "Plan" alone.
- **The share of the total time** of each operation, drawn as a bar on its line, to spot the costly step at a glance.
- A plan run still runs the statement: it stays under the switches of its writes.

## 5. Open questions

1. Do all the engines go through the common tree, DuckDB first, or DuckDB alone at first?
2. How is the plan asked for: by the button alone, the plans written by the user staying in the grid; or also by recognizing an `EXPLAIN ANALYZE` written by the user, which Prisme would then rewrite in the structured form of its engine (the text run would no longer be the user's); or both?
3. Does the button offer the plan without running too ("Plan" beside "Analyser")?
4. Is the share of the total time of each operation drawn as a bar on its line, or given in figures only?
