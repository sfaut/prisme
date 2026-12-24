# DuckDB as the internal database

This document gathers the ideas for replacing SQLite by DuckDB in the internal database of Prisme (users, connections, editors, settings, results), so that a single engine stores everything, and the questions still open. Nothing is implemented. The aim is set: everything moves to DuckDB in the end **[decided]**, after the results of the notebooks, then those of the editors (`docs/ideas/NOTEBOOK.md`, section 9).

Measures of 2026-12-24 and 2026-12-25, `@duckdb/node-api` 2.0.1-r.1 (DuckDB 2.0.1), Windows 11.

## 1. Concurrent accesses

| Case | Result |
|---|---|
| Several connections in one process | they work together: one reads while another writes, and sees the state before the transaction |
| Two transactions on different rows | both succeed |
| Two transactions on the same row | the second fails at once: "Conflict on update!" |
| A second process on the open file, even read-only | refused: the file is locked |

Prisme is one process, and its accesses to the internal database go through one connection behind a lock (`crates/server/src/api.rs`): neither the conflicts nor the lock of the file stop it. What is lost is reading the database with an external client while Prisme runs, which SQLite allows (`docs/guides/DEVELOPER.md`).

Small writes cost about the same as with SQLite (`docs/reference/PERFORMANCES.md`, chapter 23).

## 2. Integrity

`ON DELETE CASCADE` and `ON DELETE SET NULL`, on which the schema of Prisme relies, do not exist:

| Case | Result |
|---|---|
| `ON DELETE CASCADE`, `ON DELETE SET NULL`, `ON UPDATE CASCADE`, in `CREATE TABLE` or `ALTER TABLE` | refused by the parser: "FOREIGN KEY constraints cannot use CASCADE, SET NULL or SET DEFAULT" |
| Plain foreign key, parent deleted | refused while children remain |
| Plain foreign key, children then parent deleted in one transaction | refused too: the parent is still seen as referenced |
| The same in two transactions | succeeds, no longer atomic |
| Plain foreign key, update of a list column of a referenced parent | refused; a text column is updated |
| `ALTER TABLE p DROP COLUMN` on a referenced parent | refused: "there are entries that depend on it" |
| No foreign key, trigger `AFTER DELETE ON p FOR EACH ROW DELETE FROM k WHERE p = OLD.id` | the children are deleted |
| The same trigger with the foreign key kept | refused |

SQLite runs both `ON DELETE CASCADE`, over several levels, and `ON UPDATE CASCADE` (measured on 2026-12-25 with SQLite 3.53.4, `foreign_keys` on); the schema of Prisme uses no `ON UPDATE`.

No support is announced: the [roadmap of DuckDB](https://duckdb.org/roadmap) (November 2026, read on 2026-12-25) plans `ALTER TABLE` to add a foreign key, without a word on the cascades, and the [request](https://github.com/duckdb/duckdb/discussions/10851) for `ON DELETE CASCADE` (15 votes) has no answer of the maintainers among its comments.

A way around is triggers in place of the foreign keys, which does not convince (section 5, question 1). The cascade is kept; the refusal of a child without its parent is lost, and is to be checked by the code or by another trigger (not measured). A cascade over several levels (editor, result tabs, chunks) is not measured either.

Partial indexes do not exist; the schema uses none.

## 3. Separation from the queries of the user

The internal database holds the encrypted credentials and the data of every user. A notebook runs SQL written by the user in DuckDB: it has a file and an instance of its own, from which the internal database cannot be reached (proposal). One engine, several files.

## 4. Consequences

- The feature `duckdb` becomes compulsory: every build compiles DuckDB. `rusqlite` stays, for SQLite as a source.
- The migrations are written again for DuckDB, and a database of an earlier version is converted once.
- A later version of DuckDB must open the files of the previous ones; `duckdb-neo` is in beta (`docs/reference/DEPENDENCIES.md`).

## 5. Open questions

1. When to move, without cascades: stay on SQLite for everything but the results until DuckDB has them (proposal: SQLite stays in Prisme as a source anyway), go through triggers, or delete the children in the code?
2. Resistance to a crash or a power cut in the middle of a write: to measure before any move.
3. Memory and size of the file after many small writes and deletions.
4. Cascade of the triggers over several levels, and refusal of an orphan by a trigger.
