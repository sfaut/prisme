# Two internal databases: SQLite and DuckDB

This document tells why Prisme keeps its own data in two engines, what each one does well and badly, and what is awaited to keep a single one. Nothing of the DuckDB part is implemented. Settled points are marked **[decided]**, the others are proposals. Each statement gives its source: a page of the documentation, or a measure.

Measures of 2026-12-24 and 2026-12-25: `@duckdb/node-api` 2.0.1-r.1 (DuckDB 2.0.1), SQLite 3.53.4 of Node.js 26.7.0, Windows 11.

## 1. Decision

- **SQLite keeps the data of the application** **[decided]**: users, connections, editors, notebooks, settings, history. Its schema relies on `ON DELETE CASCADE` and `ON DELETE SET NULL`, which DuckDB lacks (section 3).
- **DuckDB stores the results, and them alone** **[decided]**: those of the notebooks first, then those of the editors (`docs/ideas/NOTEBOOK.md`, section 9). It keeps their types, and computes on them 20 to 130 times faster (section 4).
- **A single engine, DuckDB, stays the aim** **[decided]**: the move of the rest waits for the cascades (section 6).

The results are not under the foreign keys of SQLite any more: deleting an editor or a notebook must also delete its results in DuckDB. With one DuckDB file per notebook **[decided]**, it is the deletion of a file (`docs/roadmaps/NOTEBOOK.md`, decisions 8 and 14).

## 2. Strengths and weaknesses

| Subject | SQLite | DuckDB | Source |
|---|---|---|---|
| Cascades of the foreign keys | yes, over several levels, once `foreign_keys` is on, which `crates/server/src/store.rs` does | refused by the parser | [SQLite](https://www.sqlite.org/foreignkeys.html), measure (section 3) |
| Types | no storage of its own for a date, no exact decimal: `500044360.900001` for a sum of `500044360.90` | dates, exact decimals, lists, structures, `VARIANT` | [SQLite](https://www.sqlite.org/datatype3.html), measure (section 4) |
| Aggregates, joins, windows over 1 million rows | 394 to 795 ms | 3 to 40 ms | `docs/reference/PERFORMANCES.md`, chapter 24 |
| Size of 1 million rows | 47.0 MB | 8.9 MB | the same |
| Small committed write | 1.9 ms | 2.5 ms | the same, chapter 23 |
| Several connections in one process | several readers, one writer | several readers and writers; two changes of one row conflict | [SQLite](https://www.sqlite.org/wal.html), [DuckDB](https://duckdb.org/docs/2.0/connect/concurrency) |
| Second process on the open file | yes | refused, even to read | the same, measure |
| Process killed while writing | not measured | nothing lost: 15 kills, 3,986 committed rows | measure (section 5) |
| Partial indexes | yes, unused by Prisme | not supported | measure |
| File opened by a later version | | aim stated since version 0.10; a version before 2.0 does not read the default format of 2.0 | [DuckDB](https://duckdb.org/docs/2.0/internals/storage) |
| Driver of Prisme | `rusqlite`, stable | `duckdb-neo`, in beta, behind the feature `duckdb` | `docs/reference/DEPENDENCIES.md` |

The concurrent accesses do not stand against DuckDB: Prisme is one process, and reaches its internal database through one connection behind a lock (`crates/server/src/api.rs`). What would be lost is reading the database with an external client while Prisme runs.

## 3. Foreign keys of DuckDB

Measured on 2026-12-24 and 2026-12-25:

| Case | Result |
|---|---|
| `ON DELETE CASCADE`, `ON DELETE SET NULL`, `ON UPDATE CASCADE`, in `CREATE TABLE` or `ALTER TABLE` | "FOREIGN KEY constraints cannot use CASCADE, SET NULL or SET DEFAULT" |
| Plain foreign key, parent deleted | refused while children remain |
| Children then parent deleted in one transaction | refused too: the parent is still seen as referenced |
| The same in two transactions | succeeds, no longer atomic |
| Update of a list column of a referenced parent | refused, a [documented limit](https://duckdb.org/docs/2.0/sql/indexes#over-eager-constraint-checking-in-foreign-keys) |
| `ALTER TABLE p DROP COLUMN` on a referenced parent | refused: "there are entries that depend on it" |
| No foreign key, trigger `AFTER DELETE` that deletes the children | the children are deleted; several levels not measured |
| The same trigger with the foreign key kept | refused |

**Triggers in place of the foreign keys are set aside** **[decided]**: the cascade is kept, but a child without its parent is no longer refused.

## 4. DuckDB over a SQLite file: set aside

DuckDB reads and writes a SQLite file through its [extension `sqlite`](https://duckdb.org/docs/2.0/core_extensions/sqlite). Everything could then be stored in SQLite, DuckDB only running the queries. Set aside for the results **[decided]**, for these reasons:

- **The types are lost.** The extension reads a `DECIMAL` as a `DOUBLE` ([rules of the types](https://duckdb.org/docs/2.0/core_extensions/sqlite#data-types)): the sum of 1 million amounts gives `500044360.900001`, where DuckDB gives `500044360.90`. Lists, structures and `VARIANT` have no equivalent.
- **It is slower**: 2 to 18 times on the computations, 195 ms against 3 ms for a page of 100 rows far in the result (`docs/reference/PERFORMANCES.md`, chapter 24).
- **The file is 5 times larger** (the same chapter).
- **The extension comes from the network**: it is downloaded from the repository of DuckDB on its first use, and `duckdb-neo` 0.20001.0 only builds in `json`, `parquet` and `icu` without CMake (features of its `Cargo.toml`). Prisme is a single executable, without an external service at runtime (`CLAUDE.md`, "Stack").

It stays a way to read the data of the application from DuckDB, or to convert them on the day of the move.

## 5. Other points on DuckDB

- **Process killed**: a process committing one row at a time, killed 15 times at random instants, lost no committed row out of 3,986, and the file opened each time. A power cut is another case, not measured.
- **Process killed while it replaces a result** (2026-12-25): the rows go into `clients (partial)`, then one transaction deletes `clients`, renames the other table and updates the table that tells the run of each one. Killed 60 times, half of them aimed at this transaction: `clients` was always whole, with the right run, and no confirmed run was lost. A connection that reads `clients` during the replacement keeps the previous rows until the end of its transaction. To measure again with Prisme itself; a power cut is not measured.
- **Size of the file**: 6,000 updates of a text of 5 KB, then a `CHECKPOINT`, leave the size as it was. After deletions, [`CHECKPOINT` reclaims the space, `VACUUM` does not](https://duckdb.org/docs/2.0/operations_manual/footprint_of_duckdb/reclaiming_space).
- **Separation**: the internal database holds the encrypted credentials and the data of every user. A notebook runs SQL written by the user: its DuckDB is a file and an instance of its own, from which the internal database cannot be reached **[decided]** (`docs/roadmaps/NOTEBOOK.md`, section 6).

## 6. Moving the rest to DuckDB

- **Awaited**: `ON DELETE CASCADE` and `ON DELETE SET NULL`. Nothing is announced: the [roadmap](https://duckdb.org/roadmap) (November 2026) only plans `ALTER TABLE` to add a foreign key, and the [request](https://github.com/duckdb/duckdb/discussions/10851) has no answer of the maintainers among its comments (read on 2026-12-25).
- **To check at each new version of DuckDB** **[decided]**: the first case of section 3, the roadmap and the request. `docs/reference/DEPENDENCIES.md` recalls it at the line of `duckdb-neo`.
- **Consequences of the move**: the feature `duckdb` becomes compulsory, the migrations are written again, and a database of an earlier version is converted once. `rusqlite` stays, for SQLite as a source.
